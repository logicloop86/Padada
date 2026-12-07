use fontdue::{Font, FontSettings};
fn main() {
    for p in std::env::args().skip(1) {
        let bytes = match std::fs::read(&p) { Ok(b) => b, Err(e) => { println!("{p}: read {e}"); continue; } };
        match Font::from_bytes(bytes, FontSettings::default()) {
            Ok(f) => {
                for ch in ['😀','☺','❤','★'] {
                    let idx = f.lookup_glyph_index(ch);
                    let m = f.metrics(ch, 32.0);
                    println!("{p}: {ch} idx={idx} w={} h={}", m.width, m.height);
                }
            }
            Err(e) => println!("{p}: parse {e}"),
        }
    }
}
