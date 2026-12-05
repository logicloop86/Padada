fn main() {
    // 平台无关地给不出 ppp，这里只验证：同一块屏的 points 与 pixels 是否一致
    for m in capcap_platform::monitors() {
        println!("w={} h={} scale={} primary={}", m.bounds.w, m.bounds.h, m.scale, m.primary);
    }
}
