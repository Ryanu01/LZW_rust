# Implementing LZW Encoding in Rust: Step-by-Step Guide

LZW (Lempel–Ziv–Welch) is a lossless dictionary-based compression algorithm.
It is the algorithm behind GIF, TIFF (LZW), PDF (LZWDecode) and the Unix
`compress` tool.

This guide builds a **working encoder first**, then a matching **decoder**, and
finally explains how to turn the code stream into a real binary format.

---

## 0. Prerequisites

Install Rust (includes `cargo`):

- Rust installation guide: https://www.rust-lang.org/tools/install
- The Rust Book: https://doc.rust-lang.org/book/

Create a project:

```bash
cargo new lzw
cd lzw
```

Useful standard-library docs you will need:

- `HashMap`: https://doc.rust-lang.org/std/collections/struct.HashMap.html
- `Vec`: https://doc.rust-lang.org/std/vec/struct.Vec.html
- Slices (`&[u8]`): https://doc.rust-lang.org/std/primitive.slice.html

Background reading:

- Wikipedia, LZW: https://en.wikipedia.org/wiki/Lempel%E2%80%93Ziv%E2%80%93Welch
- Original paper, Welch 1984: https://doi.org/10.1109/MC.1984.1658943
- GIF89a spec (uses LZW): https://www.w3.org/Graphics/GIF/spec-gif89a.txt
- TIFF 6.0 spec (LZW section): https://developer.adobe.com/tiff/

---

## 1. Understand the idea before coding

The encoder maintains a **dictionary** that maps strings of bytes to integer
codes. The dictionary starts with every possible single byte:

| String | Code |
|--------|------|
| `[0x00]` | 0 |
| `[0x01]` | 1 |
| ... | ... |
| `[0xFF]` | 255 |

New codes start at **256**. The algorithm scans the input and greedily builds
the longest string `w` that is already in the dictionary:

1. Read the next byte `c`.
2. If `w + c` is in the dictionary, extend: `w = w + c`.
3. Otherwise:
   - **Output** the code for `w`.
   - **Add** `w + c` to the dictionary with the next free code.
   - Reset `w` to `c`.
4. At end of input, output the code for the final `w`.

That is the entire encoder. Everything else is bookkeeping and bit packing.

Worked example on `"TOBEORNOTTOBEORTOBEORNOT"` is available in the Wikipedia
article above — trace it by hand once, and the loop will make sense.

---

## 2. Choose your data structures

You need a map from **byte strings** to **codes**. In Rust:

```rust
use std::collections::HashMap;

// key: string of bytes, value: integer code
let mut dict: HashMap<Vec<u8>, u32> = HashMap::new();
```

Why `u32` codes instead of `u16`?

- `u16` tops out at 65535 entries.
- A `u32` code stream can represent ~4 billion entries, which is plenty for
  any realistic input. Use `u32` unless you are implementing a format that
  mandates a smaller width (GIF uses up to 12-bit codes).

> Tip: for maximum speed you can key the dictionary on `(u32 prefix_code, u8 byte)`
> instead of cloning `Vec<u8>` every iteration. Start with the simple `Vec<u8>`
> version, then optimize if needed.

---

## 3. Write the encoder

Add this to `src/lib.rs` (or `src/main.rs`):

```rust
use std::collections::HashMap;

/// Compress a byte slice into a stream of LZW codes.
///
/// Codes 0..=255 are the literal single bytes; codes >= 256 are dictionary
/// entries created during encoding.
pub fn lzw_encode(input: &[u8]) -> Vec<u32> {
    // 1. Seed the dictionary with every single byte.
    let mut dict: HashMap<Vec<u8>, u32> = HashMap::new();
    for b in 0u32..=255 {
        dict.insert(vec![b as u8], b);
    }
    let mut next_code: u32 = 256;

    // 2. Main loop.
    let mut output: Vec<u32> = Vec::new();
    let mut w: Vec<u8> = Vec::new();

    for &c in input {
        // Try to extend the current prefix with the new byte.
        let mut wc = w.clone();
        wc.push(c);

        if dict.contains_key(&wc) {
            // w + c is known: keep growing the match.
            w = wc;
        } else {
            // w + c is new: emit w, register w + c, restart at c.
            output.push(dict[&w]);
            dict.insert(wc, next_code);
            next_code += 1;
            w = vec![c];
        }
    }

    // 3. Flush the last prefix.
    if !w.is_empty() {
        output.push(dict[&w]);
    }

    output
}
```

### Why the loop looks like this

- `w` is the longest string we have matched so far that is in the dictionary.
  It is **never empty** inside the loop because we always reset it to `vec![c]`.
- On a miss we emit `w` (not `wc`), because `wc` is the *new* string; it cannot
  be emitted until it appears again later in the input.
- The final flush is required: the last match is never emitted inside the loop.

---

## 4. Write the decoder

LZW decoding rebuilds the dictionary on the fly. The subtle part is handling a
code that refers to the entry **currently being created** (the `k == next_code`
case), which is legal and common.

```rust
/// Decompress a stream of LZW codes back into the original bytes.
pub fn lzw_decode(codes: &[u32]) -> Vec<u8> {
    if codes.is_empty() {
        return Vec::new();
    }

    // Index = code, value = its byte string.
    let mut dict: Vec<Vec<u8>> = (0u32..=255).map(|b| vec![b as u8]).collect();
    let mut next_code: u32 = 256;

    let mut prev = dict[codes[0] as usize].clone();
    let mut output = prev.clone();

    for &k in &codes[1..] {
        let entry = if (k as usize) < dict.len() {
            // Code already exists.
            dict[k as usize].clone()
        } else if k == next_code {
            // Special case: code is the entry we are about to add.
            let mut e = prev.clone();
            e.push(prev[0]);
            e
        } else {
            panic!("corrupt LZW stream: invalid code {k}");
        };

        output.extend_from_slice(&entry);

        // Add prev + first byte of entry to the dictionary.
        let mut new_entry = prev.clone();
        new_entry.push(entry[0]);
        dict.push(new_entry);
        next_code += 1;

        prev = entry;
    }

    output
}
```

---

## 5. Test it round-trips

Add tests in the same file:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_empty() {
        assert_eq!(lzw_decode(&lzw_encode(b"")), b"");
    }

    #[test]
    fn roundtrip_short() {
        let data = b"TOBEORNOTTOBEORTOBEORNOT";
        assert_eq!(lzw_decode(&lzw_encode(data)), data);
    }

    #[test]
    fn roundtrip_all_bytes() {
        let data: Vec<u8> = (0..=255u8).collect();
        assert_eq!(lzw_decode(&lzw_encode(&data)), data);
    }

    #[test]
    fn compresses_repetition() {
        let data = vec![b'a'; 10_000];
        let codes = lzw_encode(&data);
        // A long run of one byte collapses to very few codes.
        assert!(codes.len() < 200, "got {} codes", codes.len());
    }
}
```

Run them:

```bash
cargo test
```

---

## 6. From codes to a real compressed file (bit packing)

A `Vec<u32>` is not yet "compressed" — each code still occupies 4 bytes.
Real formats pack codes into **variable-width bit fields**:

- After the dictionary passes 511 entries, codes need 10 bits.
- After 1023, 11 bits, and so on up to 12 bits (GIF) or more.
- Bits are packed **least-significant-bit first** in GIF.
- The decoder must switch widths at exactly the same moments as the encoder.

Sketch of the bit writer:

```rust
struct BitWriter {
    buf: Vec<u8>,
    bit_pos: u8,   // bits used in the last byte
    acc: u32,      // pending bits
}

impl BitWriter {
    fn new() -> Self {
        Self { buf: Vec::new(), bit_pos: 0, acc: 0 }
    }

    /// Write the low `width` bits of `code`, LSB-first.
    fn write(&mut self, code: u32, width: u8) {
        self.acc |= code << self.bit_pos;
        self.bit_pos += width;

        while self.bit_pos >= 8 {
            self.buf.push((self.acc & 0xFF) as u8);
            self.acc >>= 8;
            self.bit_pos -= 8;
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bit_pos > 0 {
            self.buf.push((self.acc & 0xFF) as u8);
        }
        self.buf
    }
}
```

Then choose the width while emitting. In a GIF-style encoder you also reserve
special codes:

- `256` = **Clear Code** — resets the dictionary.
- `257` = **End of Information** — marks the stream end.
- New dictionary entries therefore start at `258`.

This is exactly why GIF dictionaries are limited to 4096 entries and reset via
the clear code when full.

---

## 7. Encoding order vs. compression ratio

A few practical notes once the basic version works:

1. **Dictionary reset / overflow.** Decide what happens when `next_code`
   reaches the code width limit. Options: stop adding entries, or emit a clear
   code and start over (GIF does the latter).
2. **Input is bytes, dictionary is strings.** `Vec<u8>` keys clone a lot. If
   profiling shows this hurts, switch to `HashMap<(u32, u8), u32>` where the
   `u32` is the code of the prefix.
3. **Preallocating.** `Vec::with_capacity(input.len())` on the output and
   `HashMap::with_capacity(...)` on the dictionary gives a small speedup.
4. **Streaming.** For large files, process in chunks and keep the dictionary
   across chunks, using the clear/end codes to delimit logical streams.
5. **Correctness first.** Compare `lzw_decode(lzw_encode(x)) == x` on random and
   adversarial data (all-same bytes, all-distinct bytes, text, binary) before
   micro-optimizing.

---

## 8. Suggested file layout

```
lzw/
├── Cargo.toml
└── src/
    ├── lib.rs      # lzw_encode, lzw_decode, tests
    └── main.rs     # optional CLI wrapper (read file, encode, write file)
```

A tiny CLI wrapper:

```rust
use std::env;
use std::fs;

fn main() {
    let path = env::args().nth(1).expect("usage: lzw <file>");
    let data = fs::read(&path).expect("read failed");
    let codes = lzw::lzw_encode(&data);
    println!("{} bytes -> {} codes", data.len(), codes.len());
}
```

---

## 9. Checklist

- [ ] Dictionary seeded with all 256 single bytes.
- [ ] `next_code` starts at 256 (or 258 if using clear/end codes).
- [ ] On a miss you emit `w`, then add `w + c`, then set `w = c`.
- [ ] Final `w` is flushed after the loop.
- [ ] Decoder handles the `k == next_code` self-referential case.
- [ ] Round-trip tests pass on empty, text, all-bytes and repeated data.
- [ ] If writing a file format, codes are bit-packed with matching widths.

## References

- LZW overview — https://en.wikipedia.org/wiki/Lempel%E2%80%93Ziv%E2%80%93Welch
- Welch, T. A. (1984), "A Technique for High-Performance Data Compression" —
  https://doi.org/10.1109/MC.1984.1658943
- GIF89a specification — https://www.w3.org/Graphics/GIF/spec-gif89a.txt
- TIFF 6.0 specification — https://developer.adobe.com/tiff/
- Rust `HashMap` — https://doc.rust-lang.org/std/collections/struct.HashMap.html
- The Rust Book — https://doc.rust-lang.org/book/
