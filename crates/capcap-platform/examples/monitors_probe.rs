fn main() {
    let monitors = capcap_platform::monitors();
    println!("monitors = {}", monitors.len());
    for m in &monitors {
        println!(
            "  bounds x={} y={} w={} h={}  scale={}  primary={}  name={}",
            m.bounds.x, m.bounds.y, m.bounds.w, m.bounds.h, m.scale, m.primary, m.name
        );
    }
    if let Some(b) = capcap_platform::virtual_bounds(&monitors) {
        println!("virtual_bounds w={} h={} x={} y={}", b.w, b.h, b.x, b.y);
    }
    match capcap_platform::capture_virtual_screen() {
        Ok(s) => println!("snapshot {}x{} bounds w={} h={}", s.image.width(), s.image.height(), s.bounds.w, s.bounds.h),
        Err(e) => println!("capture err: {e:?}"),
    }
}
