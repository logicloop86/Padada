//! 显示器几何探针：排查多屏 / 缩放 / 坐标单位问题时先跑这个。
//!
//! ```text
//! cargo run -p capcap-platform --example monitors_probe
//! ```
//!
//! 输出每一块屏的**逻辑点**矩形与 scale、虚拟桌面外接矩形、快照像素尺寸、
//! 以及指针当前落在哪块屏。单位为逻辑点（见 `api::MonitorInfo` 文档）。

fn main() {
    let monitors = capcap_platform::monitors();
    println!("monitors = {}", monitors.len());
    for m in &monitors {
        println!(
            "  bounds x={} y={} w={} h={}  scale={}  primary={}  name={}",
            m.bounds.x, m.bounds.y, m.bounds.w, m.bounds.h, m.scale, m.primary, m.name
        );
    }
    match capcap_platform::virtual_bounds(&monitors) {
        Some(vb) => println!(
            "virtual_bounds x={} y={} w={} h={}",
            vb.x, vb.y, vb.w, vb.h
        ),
        None => println!("virtual_bounds: 无显示器"),
    }
    match capcap_platform::capture_virtual_screen() {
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
    match capcap_platform::monitor_under_pointer() {
        Some(m) => {
            println!(
                "pointer 所在屏 x={} y={} w={} h={}",
                m.bounds.x, m.bounds.y, m.bounds.w, m.bounds.h
            );
            match capcap_platform::capture_screen(m.bounds) {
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
        }
        None => println!("pointer 所在屏: 未知"),
    }
}
