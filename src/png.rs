//! Pictures of the screen, written as PNG: small enough, as lines and dots repeat a lot once stretched.
use crate::carts::crc;

/// Bits from the lowest up; codes of Huffman come with their highest bit first.
#[derive(Default)]
struct Bits { out: Vec<u8>, now: u64, n: u32 }
impl Bits {
    fn put(&mut self, v: u32, n: u32) {
        self.now |= (v as u64) << self.n;
        self.n += n;
        while self.n >= 8 { self.out.push(self.now as u8); self.now >>= 8; self.n -= 8; }
    }
    fn code(&mut self, v: u32, n: u32) { self.put(v.reverse_bits() >> (32 - n), n); }
    /// The usual table of deflate.
    fn sign(&mut self, s: u32) { match s { 0..=143 => self.code(0x30 + s, 8), 144..=255 => self.code(0x190 + s - 144, 9), 256..=279 => self.code(s - 256, 7), _ => self.code(0xC0 + s - 280, 8) } }
}
/// A single block: each three bytes are looked for where they were last seen.
fn deflate(d: &[u8]) -> Vec<u8> {
    let mut b = Bits::default();
    b.put(3, 3);
    let mut seen = vec![usize::MAX; 1 << 15];
    let mut i = 0;
    while i < d.len() {
        let mut n = 0;
        if i + 3 <= d.len() {
            let h = (u32::from_le_bytes([d[i], d[i + 1], d[i + 2], 0]).wrapping_mul(0x9E37_79B1) >> 17) as usize;
            let was = std::mem::replace(&mut seen[h], i);
            if was < i && i - was <= 32768 { n = d[i..].iter().zip(&d[was..]).take(258).take_while(|(a, b)| a == b).count(); }
            if n >= 3 {
                // Lengths, then distances: groups twice as large every four, or every two.
                let (l, far) = (n as u32 - 3, (i - was) as u32 - 1);
                if n == 258 { b.sign(285); } else if l < 8 { b.sign(257 + l); } else { let e = 29 - l.leading_zeros(); b.sign(257 + e * 4 + (l >> e)); b.put(l & ((1 << e) - 1), e); }
                if far < 4 { b.code(far, 5); } else { let e = 30 - far.leading_zeros(); b.code(e * 2 + (far >> e), 5); b.put(far & ((1 << e) - 1), e); }
            }
        }
        if n >= 3 { i += n; } else { b.sign(d[i] as u32); i += 1; }
    }
    b.sign(256);
    b.put(0, 7);
    b.out
}
/// Dots, `w` in a line.
pub fn write(dots: &[u32], w: usize) -> Vec<u8> {
    let h = dots.len() / w;
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        // What changes from the line above.
        raw.push(2);
        for x in 0..w { let (a, b) = (dots[y * w + x].to_le_bytes(), if y > 0 { dots[(y - 1) * w + x] } else { 0 }.to_le_bytes()); raw.extend([2, 1, 0].map(|k| a[k].wrapping_sub(b[k]))); }
    }
    let (x, y) = raw.chunks(5552).fold((1u32, 0u32), |(mut x, mut y), l| { for &c in l { x += c as u32; y += x; } (x % 65521, y % 65521) });
    let packed = [&[0x78, 1][..], &deflate(&raw), &(y << 16 | x).to_be_bytes()].concat();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let head = [&(w as u32).to_be_bytes()[..], &(h as u32).to_be_bytes(), &[8, 2, 0, 0, 0]].concat();
    for (name, body) in [(b"IHDR", &head), (b"IDAT", &packed), (b"IEND", &vec![])] {
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(name);
        out.extend(body);
        out.extend(crc(&[&name[..], body].concat()).to_be_bytes());
    }
    out
}

/// Read back by Windows.
#[test]
fn pictures_come_back() {
    let mut r = 1u32;
    for w in [1, 7, 300] {
        let d: Vec<u32> = (0..w * 200).map(|i| { r = r.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); if i / w % 50 < 25 { (i % w / 9 * 0x030501) as u32 & 0xFFFFFF } else { r >> 8 } }).collect();
        assert!(crate::image::read(&write(&d, w)) == Some((w, d)), "{w}");
    }
}
