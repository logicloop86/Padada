//! 显示器几何探针：排查多屏 / 缩放 / 坐标单位问题时先跑这个。
//!
//! ```text
//! cargo run -p padada-platform --example monitors_probe
//! ```
//!
//! 输出每一块屏的**逻辑点**矩形与 scale、虚拟桌面外接矩形、快照像素尺寸、
//! 以及指针当前落在哪块屏。单位为逻辑点（见 `api::MonitorInfo` 文档）。

fn main() {
    let monitors = padada_platform::monitors();
    println!("monitors = {}", monitors.len());
    for m in &monitors {
        println!(
            "  bounds x={} y={} w={} h={}  scale={}  primary={}  name={}",
            m.bounds.x, m.bounds.y, m.bounds.w, m.bounds.h, m.scale, m.primary, m.name
        );
    }
    match padada_platform::virtual_bounds(&monitors) {
        Some(vb) => println!(
            "virtual_bounds x={} y={} w={} h={}",
            vb.x, vb.y, vb.w, vb.h
        ),
        None => println!("virtual_bounds: 无显示器"),
    }
    match padada_platform::capture_virtual_screen() {
        Ok(s) => println!(
            "snapshot {}x{} bounds w={} h={} image_scale={}",
            s.image.width(),
            s.image.height(),
            s.bounds.w,
            s.bounds.h,
            s.image_scale
        ),
        Err(e) => println!("snapshot 失败: {e}"),
    }
    match padada_platform::monitor_under_pointer() {
        Some(m) => {
            println!(
                "pointer 所在屏 x={} y={} w={} h={}",
                m.bounds.x, m.bounds.y, m.bounds.w, m.bounds.h
            );
            match padada_platform::capture_screen(m.bounds) {
                Ok(s) => println!(
                    "该屏抓图 {}x{} image_scale={} （应为 {}x{} 的 {} 倍）",
                    s.image.width(),
                    s.image.height(),
                    s.image_scale,
                    m.bounds.w,
                    m.bounds.h,
                    s.image_scale
                ),
                Err(e) => println!("该屏抓图失败: {e}"),
            }
            // 性能基线：`--bench` 量的是帧时间，抓屏本身的耗时只能在这里量。
            // 连续抓 5 次取中位数，避免第一次的设备/会话初始化混进来。
            let mut ms = Vec::new();
            let gap = if std::env::var_os("PADADA_PROBE_STATIC").is_some() {
                std::time::Duration::from_secs(2)
            } else {
                std::time::Duration::ZERO
            };
            for _ in 0..5 {
                // 让桌面静止一会儿，复现"用户触发截图前没动过鼠标"的情形。
                if !gap.is_zero() {
                    std::thread::sleep(gap);
                }
                let t = std::time::Instant::now();
                let ok = padada_platform::capture_screen(m.bounds).is_ok();
                if ok {
                    ms.push(t.elapsed().as_secs_f64() * 1000.0);
                }
            }
            // 需要肉眼核对通道顺序（BGRA vs RGBA）时：PADADA_PROBE_SAVE=1 存一张 PNG。
            if std::env::var_os("PADADA_PROBE_SAVE").is_some() {
                if let Ok(s) = padada_platform::capture_screen(m.bounds) {
                    let _ = std::fs::create_dir_all("target");
                    let _ = s.image.save("target/probe_capture.png");
                    println!("已保存 target/probe_capture.png");
                }
            }
            if !ms.is_empty() {
                ms.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                println!(
                    "该屏抓图耗时（{} 次）：min {:.2} / median {:.2} / max {:.2} ms",
                    ms.len(),
                    ms[0],
                    ms[ms.len() / 2],
                    ms[ms.len() - 1]
                );
            }
        }
        None => println!("pointer 所在屏: 未知"),
    }
}