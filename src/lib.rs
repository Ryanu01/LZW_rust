use std::collections::HashMap;

pub fn lzw_encode(input: &[u8]) -> Vec<u32> {
    // first we need to seed the
    // dictionary
    //test
    let mut dict: HashMap<Vec<u8>, u32> = HashMap::new();
    for b in 0u32..=255 {
        dict.insert(vec![b as u8], b);
    }

    let mut next_code: u32 = 256;

    //The main loop that does the checking and thing..

    let mut output: Vec<u32> = Vec::new();
    let mut w: Vec<u8> = Vec::new();

    for &c in input {
        let mut wc = w.clone();
        wc.push(c);

        if dict.contains_key(&wc) {
            //keep growing w + c
            w = wc;
        } else {
            output.push(dict[&w]);
            dict.insert(wc, next_code);
            next_code += 1;
            w = vec![c];
        }
    }

    if !w.is_empty() {
        output.push(dict[&w]);
    }

    output
}

pub fn lzw_decode(codes: &[u32]) -> Vec<u8> {
    if codes.is_empty() {
        return Vec::new();
    }

    let mut dict: Vec<Vec<u8>> = (0u32..=255).map(|b| vec![b as u8]).collect();
    let mut next_code: u32 = 256;

    let mut prev = dict[codes[0] as usize].clone();
    let mut output = prev.clone();

    for &k in &codes[1..] {
        let entry = if (k as usize) < dict.len() {
            //Code already exists
            dict[k as usize].clone()
        } else if k == next_code {
            // code is the entry we are about to add
            let mut e = prev.clone();
            e.push(prev[0]);
            e
        } else {
            panic!("corrupt LZW stream: invalid code {k}");
        };

        output.extend_from_slice(&entry);
        // Add prev + first byte of entry to dictionary let mut new_entry = prev.clone(); new_entry.push(entry[0]);
        let mut new_entry = prev.clone();
        new_entry.push(entry[0]);
        dict.push(new_entry);
        next_code += 1;
        prev = entry;
    }

    output
}

fn code_width(next_code: u32) -> u8 {
    let mut width = 9u8;
    while width < 32 && (1u64 << width) < next_code as u64 {
        width += 1;
    }
    width
}

pub struct BitWriter {
    buf: Vec<u8>,
    acc: u64,
    nbits: u8,
}

impl BitWriter {
    pub fn new() -> Self {
        Self {
            buf: Vec::new(),
            acc: 0,
            nbits: 0,
        }
    }

    pub fn write(&mut self, code: u32, width: u8) {
        self.acc |= (code as u64) << self.nbits;
        self.nbits += width;
        while self.nbits >= 8 {
            self.buf.push((self.acc & 0xFF) as u8);
            self.acc >>= 8;
            self.nbits -= 8;
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        if self.nbits > 0 {
            self.buf.push((self.acc & 0xFF) as u8);
        }
        self.buf
    }
}

impl Default for BitWriter {
    fn default() -> Self {
        Self::new()
    }
}

pub struct BitReader<'a> {
    buf: &'a [u8],
    pos: usize,
    acc: u64,
    nbits: u8,
}

impl<'a> BitReader<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            acc: 0,
            nbits: 0,
        }
    }

    pub fn read(&mut self, width: u8) -> Option<u32> {
        while self.nbits < width {
            if self.pos >= self.buf.len() {
                return None;
            }

            self.acc |= (self.buf[self.pos] as u64) << self.nbits;
            self.pos += 1;
            self.nbits += 8;
        }

        let mask = (1u64 << width) - 1;
        let value = (self.acc & mask) as u32;
        self.acc >>= width;
        self.nbits -= width;
        Some(value)
    }
}

pub fn lzw_encode_bytes(input: &[u8]) -> Vec<u8> {
    let codes = lzw_encode(input);
    let mut bw = BitWriter::new();
    for (i, &code) in codes.iter().enumerate() {
        // here at this pos the next free code for the encodes is 256 + i
        bw.write(code, code_width(256 + i as u32));
    }
    bw.finish()
}

pub fn lzw_decode_bytes(bytes: &[u8]) -> Vec<u8> {
    let mut br = BitReader::new(bytes);
    let mut codes: Vec<u32> = Vec::new();
    loop {
        let pos = codes.len() as u32 + 1;
        let width = code_width(255 + pos.max(2));
        match br.read(width) {
            Some(code) => codes.push(code),
            None => break,
        }
    }
    lzw_decode(&codes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_roundtrip_short() {
        let data = b"TOBEORNOTTOBEORTOBEORNOT";
        assert_eq!(lzw_decode_bytes(&lzw_encode_bytes(data)), data);
    }

    #[test]
    fn packed_roundtrip_all_bytes() {
        let data: Vec<u8> = (0..=255u8).collect();
        assert_eq!(lzw_decode_bytes(&lzw_encode_bytes(&data)), data);
    }

    #[test]
    fn packed_roundtrip_crosses_width_boundary() {
        // Varied, long input grows the dictionary past 256/512 entries,
        // forcing the code width from 9 -> 10 -> 11 bits.
        let text = b"the quick brown fox jumps over the lazy dog. ";
        let mut data = Vec::new();
        for _ in 0..5_000 {
            data.extend_from_slice(text);
        }
        let packed = lzw_encode_bytes(&data);
        assert_eq!(lzw_decode_bytes(&packed), data);
    }

    #[test]
    fn packed_is_smaller_than_raw_codes() {
        let text = b"the quick brown fox jumps over the lazy dog. ";
        let mut data = Vec::new();
        for _ in 0..1_000 {
            data.extend_from_slice(text);
        }
        let codes = lzw_encode(&data);
        let packed = lzw_encode_bytes(&data);
        assert!(packed.len() < codes.len() * 4);
    }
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
