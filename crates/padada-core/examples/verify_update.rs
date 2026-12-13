fn main() {
    let path = std::env::args().nth(1).expect("usage: verify_update <latest.json>");
    let body = std::fs::read_to_string(&path).expect("read manifest");
    let m = padada_core::update::parse_manifest(&body).expect("parse");
    padada_core::update::verify_manifest(&m, padada_core::update::UPDATE_PUBLIC_KEY)
        .expect("signature");
    println!("signature OK: v{}", m.version);
}
