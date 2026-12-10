use std::fs;
fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "tests/fixtures/sample.gif".to_string());
    let bytes = fs::read(&path).expect("read gif");

    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::Indexed);
    let mut decoder = opts.read_info(&bytes[..]).expect("parse gif");

    let mut raw = Vec::new();
    while let Some(frame) = decoder.read_next_frame().expect("decode frame") {
        raw.extend_from_slice(&frame.buffer);
    }

    assert!(!raw.is_empty(), "no pixel data decoded");

    let packed = lzw::lzw_encode_bytes(&raw);
    let back = lzw::lzw_decode_bytes(&packed);
    assert_eq!(back, raw, "round-trip mismatch");

    println!(
        "pixels: {} bytes -> lzw: {} bytes ({:.1}%)",
        raw.len(),
        packed.len(),
        packed.len() as f64 / raw.len() as f64 * 100.0
    );

    println!("round-trip OK");
}
