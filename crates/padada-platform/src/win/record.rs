//! 录屏（Windows）：调用 ffmpeg 的 gdigrab。
//!
//! 不自己实现编码/封装：ffmpeg 是这类功能的事实标准，且能直接出 MP4/GIF。
//! 找不到 ffmpeg 时返回 Failed，界面提示而不是崩溃。

use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::api::{PlatformError, RecordRequest, Recorder, RecorderBackend};

pub struct WinRecorder;

impl RecorderBackend for WinRecorder {
    fn supported(&self) -> bool {
        true
    }

    fn start(&self, req: &RecordRequest) -> Result<Box<dyn Recorder>, PlatformError> {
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

        let child = Command::new("ffmpeg")
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                PlatformError::Failed(anyhow::Error::msg(format!(
                    "启动 ffmpeg 失败（请确认已在 PATH 中）：{e}"
                )))
            })?;
        Ok(Box::new(FfmpegRecorder {
            child: Some(child),
            temp,
            final_path,
            gif: req.gif,
        }))
    }
}

struct FfmpegRecorder {
    child: Option<Child>,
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
            let ok = Command::new("ffmpeg")
                .args([
                    "-y",
                    "-i",
                    &self.temp.display().to_string(),
                    "-vf",
                    "fps=12,scale=iw:-1:flags=lanczos",
                    &self.final_path.display().to_string(),
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                let _ = std::fs::remove_file(&self.temp);
                return Ok(self.final_path.clone());
            }
        }
        Ok(self.temp.clone())
    }
}
