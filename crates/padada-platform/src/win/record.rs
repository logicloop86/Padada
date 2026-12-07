//! Windows 原生 MP4 录制，以及迁移期间的兼容路径。

mod capture;
mod native;
mod video;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::api::{Capability, PlatformError, RecordRequest, Recorder, RecorderBackend};

/// 按优先级查找 ffmpeg：显式路径 → PADADA_FFMPEG → 程序目录 → LOCALAPPDATA\padada\bin → PATH → C:\ffmpeg\bin。
pub fn convert_to_gif_with(ffmpeg: &Path, input: &Path, output: &Path) -> Result<(), PlatformError> {
    let status = Command::new(ffmpeg)
        .args([
            "-y",
            "-i",
            &input.display().to_string(),
            "-vf",
            "fps=12,scale=iw:-1:flags=lanczos",
            &output.display().to_string(),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| {
            PlatformError::Failed(anyhow::Error::msg(format!("启动 ffmpeg 转 GIF 失败：{e}")))
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(PlatformError::Failed(anyhow::Error::msg(format!(
            "ffmpeg 转 GIF 失败（{}）",
            output.display()
        ))))
    }
}

fn find_ffmpeg(explicit: Option<&Path>) -> Option<PathBuf> {
    let check = |p: &Path| p.is_file();

    if let Some(p) = explicit {
        if check(p) {
            return Some(p.to_path_buf());
        }
    }
    if let Some(p) = std::env::var_os("PADADA_FFMPEG") {
        let p = PathBuf::from(p);
        if check(&p) {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in ["ffmpeg.exe", "ffmpeg"] {
                let p = dir.join(name);
                if check(&p) {
                    return Some(p);
                }
            }
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let p = PathBuf::from(local).join("padada").join("bin").join("ffmpeg.exe");
        if check(&p) {
            return Some(p);
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            for name in ["ffmpeg.exe", "ffmpeg"] {
                let p = dir.join(name);
                if check(&p) {
                    return Some(p);
                }
            }
        }
    }
    let fallback = PathBuf::from(r"C:\ffmpeg\bin\ffmpeg.exe");
    if check(&fallback) {
        return Some(fallback);
    }
    None
}

pub struct WinRecorder;

impl RecorderBackend for WinRecorder {
    fn supported(&self) -> bool {
        true
    }

    fn gif_supported(&self) -> bool {
        true
    }

    fn microphone_supported(&self) -> bool {
        true
    }

    fn needs_ffmpeg(&self, request: &RecordRequest) -> bool {
        request.gif || request.mic.is_some()
    }

    fn locate_ffmpeg(&self, explicit: Option<&Path>) -> Option<PathBuf> {
        find_ffmpeg(explicit)
    }

    fn convert_to_gif(
        &self,
        input: &Path,
        output: &Path,
        ffmpeg: Option<&Path>,
    ) -> Result<(), PlatformError> {
        let ffmpeg = find_ffmpeg(ffmpeg).ok_or_else(|| {
            PlatformError::Failed(anyhow::Error::msg(
                "未找到 ffmpeg.exe，无法把录制转成 GIF",
            ))
        })?;
        convert_to_gif_with(&ffmpeg, input, output)
    }

    fn start(&self, req: &RecordRequest) -> Result<Box<dyn Recorder>, PlatformError> {
        if req.system_audio {
            return Err(PlatformError::Unsupported(Capability::Record));
        }
        if !self.needs_ffmpeg(req) {
            return native::NativeRecorder::start(req.clone())
                .map(|recorder| Box::new(recorder) as Box<dyn Recorder>);
        }
        let Some(ffmpeg) = find_ffmpeg(req.ffmpeg.as_deref()) else {
            return Err(PlatformError::Failed(anyhow::Error::msg(
                "未找到 ffmpeg.exe。请安装 ffmpeg 并加入 PATH，或把 ffmpeg.exe 放到 padada.exe 同目录，或在提示时手动选择。",
            )));
        };
        let final_path = req.output.clone();
        let temp = if req.gif {
            final_path.with_extension("mp4")
        } else {
            final_path.clone()
        };
        let mut args: Vec<String> = vec![
            "-y".into(),
            "-f".into(),
            "gdigrab".into(),
            "-framerate".into(),
            req.fps.clamp(10, 60).to_string(),
        ];
        if let Some(r) = req.region {
            args.extend([
                "-offset_x".into(),
                r.x.to_string(),
                "-offset_y".into(),
                r.y.to_string(),
                "-video_size".into(),
                format!("{}x{}", r.width.max(2), r.height.max(2)),
            ]);
        }
        args.extend(["-i".into(), "desktop".into()]);
        if let Some(mic) = &req.mic {
            args.push("-f".into());
            args.push("dshow".into());
            args.push("-i".into());
            args.push(format!("audio={mic}"));
        }
        args.extend([
            "-c:v".into(),
            "libx264".into(),
            "-preset".into(),
            "ultrafast".into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
        ]);
        if req.mic.is_some() {
            args.push("-c:a".into());
            args.push("aac".into());
            args.push("-shortest".into());
        }
        args.push(temp.display().to_string());

        let child = Command::new(&ffmpeg)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                PlatformError::Failed(anyhow::Error::msg(format!(
                    "启动 ffmpeg 失败（{}）：{e}",
                    ffmpeg.display()
                )))
            })?;
        Ok(Box::new(FfmpegRecorder {
            child: Some(child),
            ffmpeg,
            temp,
            final_path,
            gif: req.gif,
        }))
    }
}

struct FfmpegRecorder {
    child: Option<Child>,
    ffmpeg: PathBuf,
    temp: PathBuf,
    final_path: PathBuf,
    gif: bool,
}

impl Recorder for FfmpegRecorder {
    fn stop(&mut self) -> Result<PathBuf, PlatformError> {
        if let Some(mut child) = self.child.take() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(b"q\n");
                let _ = stdin.flush();
            }
            // 给 ffmpeg 最多 5 秒收尾；超时直接杀掉。
            let mut done = false;
            for _ in 0..50 {
                match child.try_wait() {
                    Ok(Some(_)) => {
                        done = true;
                        break;
                    }
                    Ok(None) => std::thread::sleep(Duration::from_millis(100)),
                    Err(_) => break,
                }
            }
            if !done {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        if self.gif && self.temp.exists() {
            if convert_to_gif_with(&self.ffmpeg, &self.temp, &self.final_path).is_ok() {
                let _ = std::fs::remove_file(&self.temp);
                return Ok(self.final_path.clone());
            }
        }
        Ok(self.temp.clone())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_ffmpeg_path_wins() {
        let dir = std::env::temp_dir().join(format!("padada-ffmpeg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ffmpeg.exe");
        std::fs::write(&path, b"x").unwrap();
        assert_eq!(find_ffmpeg(Some(&path)), Some(path.clone()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
