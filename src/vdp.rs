//! The picture, line by line: the chip of the Master System, with the modes it keeps from the SG-1000.
use crate::sms::{Sms, VRAM, W};

/// Each bit of a byte in its own byte, the highest first.
const SPREAD: [u64; 256] = { let mut t = [0; 256]; let mut k = 0; while k < 256 { let mut b = 0; while b < 8 { t[k] |= ((k as u64) >> (7 - b) & 1) << (b * 8); b += 1; } k += 1; } t };
const EACH: u64 = 0x0101_0101_0101_0101;
/// Before everything else: a dot of the background that hides sprites.
const FRONT: u8 = 0x80;
/// The sixteen colours of the older modes.
const OLD: [u32; 16] = [0, 0, 0x00AA00, 0x00FF00, 0x000055, 0x0000FF, 0x550000, 0x00FFFF, 0xAA0000, 0xFF0000, 0x555500, 0xFFFF00, 0x005500, 0xFF00FF, 0x555555, 0xFFFFFF];
pub fn color(v: u8) -> u32 { (v as u32 & 3) * 85 << 16 | (v as u32 >> 2 & 3) * 85 << 8 | (v as u32 >> 4 & 3) * 85 }

pub const COLLISION: u8 = 0x20;
pub const OVERFLOW: u8 = 0x40;

impl Sms {
    fn modern(&self) -> bool { self.io.v[0] & 4 != 0 }
    /// Lines of the picture as the game asks now.
    pub fn tall(&self) -> u32 {
        let v = &self.io.v;
        if v[0] & 6 != 6 { return 192; }
        match v[1] & 0x18 { 0x10 => 224, 8 => 240, _ => 192 }
    }
    /// Draws line `y`; sprites are looked at even when nothing is shown, for the game asks about them.
    pub fn line(&mut self, y: usize) {
        let v = self.io.v;
        let lit = v[1] & 0x40 != 0;
        let mut top = [0u8; W];
        let mut low = [0u8; W];
        if !self.modern() {
            if lit { if v[1] & 0x10 == 0 { self.old_sprites(y, &mut top); } if !self.skip { self.old_layer(y, &mut low); } }
            if self.skip { return; }
            let back = OLD[v[7] as usize & 15];
            for ((o, &b), &s) in self.dots[y * W..(y + 1) * W].iter_mut().zip(&low).zip(&top) { let c = if s != 0 { s } else { b }; *o = if c == 0 { back } else { OLD[c as usize & 15] }; }
            return;
        }
        if lit { self.sprites(y, &mut top); }
        if self.skip { return; }
        let back = 16 | v[7] & 15;
        if lit { self.layer(y, &mut low, back); } else { low = [back; W]; top = [0; W]; }
        for ((o, &b), &s) in self.dots[y * W..(y + 1) * W].iter_mut().zip(&low).zip(&top) {
            *o = self.inks[if s != 0 && (b & FRONT == 0 || b & 15 == 0) { s | 16 } else { b & 31 } as usize];
        }
        if v[0] & 0x20 != 0 { let c = self.inks[back as usize]; self.dots[y * W..y * W + 8].fill(c); }
    }
    fn layer(&self, y: usize, out: &mut [u8; W], back: u8) {
        let v = &self.io.v;
        let big = self.io.tall > 192;
        let x = if v[0] & 0x40 != 0 && y < 16 { 0 } else { v[8] as usize };
        let base = if big { (v[2] as usize & 12) << 10 | 0x700 } else { (v[2] as usize & 14) << 10 };
        // The first model mixes the lowest bit of this register in the address.
        let mask = if self.japan && v[2] & 1 == 0 && !big { !0x400 } else { !0 };
        let high = if big { 256 } else { 224 };
        let fine = x & 7;
        out[..fine].fill(back);
        for k in 0..32 {
            let at = k * 8 + fine;
            let scroll = if v[0] & 0x80 != 0 && k >= 24 { 0 } else { self.io.scroll as usize };
            let row = (y + scroll) % high;
            let col = (k + 32 - (x >> 3)) & 31;
            let n = VRAM + ((base + (row >> 3) * 64 + col * 2) & mask);
            let e = self.mem[n] as usize | (self.mem[n + 1] as usize) << 8;
            let r = if e & 0x400 != 0 { 7 - (row & 7) } else { row & 7 };
            let dots = self.eight((e & 511) * 32 + r * 4, e & 0x200 != 0) | ((e >> 11 & 1) << 4 | (e >> 12 & 1) << 7) as u64 * EACH;
            let b = dots.to_le_bytes();
            if at + 8 <= W { out[at..at + 8].copy_from_slice(&b); } else { out[at..].copy_from_slice(&b[..W - at]); }
        }
    }
    /// Eight dots of a tile: `at` in the memory of the picture.
    fn eight(&self, at: usize, flip: bool) -> u64 {
        let p: [u8; 4] = self.mem[VRAM + at..VRAM + at + 4].try_into().unwrap();
        let p = if flip { p.map(|b| b.reverse_bits()) } else { p };
        SPREAD[p[0] as usize] | SPREAD[p[1] as usize] << 1 | SPREAD[p[2] as usize] << 2 | SPREAD[p[3] as usize] << 3
    }
    fn sprites(&mut self, y: usize, out: &mut [u8; W]) {
        let v = self.io.v;
        let zoom = v[1] as usize & 1;
        let tall = v[1] & 2 != 0;
        let h = (if tall { 16 } else { 8 }) << zoom;
        let table = VRAM + ((v[5] as usize & 0x7E) << 7);
        let tiles = (v[6] as usize & 4) << 11;
        let (mut n, mut hit) = (0, false);
        for k in 0..64 {
            let at = self.mem[table + k] as usize;
            if at == 0xD0 && self.io.tall == 192 { break; }
            // Those just above the picture have the highest numbers.
            let line = (y + 255 - at) & 255;
            if line >= h { continue; }
            n += 1;
            if n == 9 { self.io.status |= OVERFLOW; }
            if n > 8 && !self.all { break; }
            let x = self.mem[table + 128 + k * 2] as i32 - if v[0] & 8 != 0 { 8 } else { 0 };
            let t = self.mem[table + 129 + k * 2] as usize & if tall { 0xFE } else { 0xFF };
            let dots = self.eight(tiles + t * 32 + (line >> zoom) * 4, false);
            if dots == 0 { continue; }
            let dots = dots.to_le_bytes();
            for i in 0..8 << zoom {
                let (d, p) = (dots[i >> zoom], x + i as i32);
                if d == 0 || !(0..W as i32).contains(&p) { continue; }
                let o = &mut out[p as usize];
                if *o == 0 { *o = d; } else if n <= 8 { hit = true; }
            }
        }
        if hit { self.io.status |= COLLISION; }
    }

    // ---- Modes of the SG-1000 ----
    fn old_layer(&self, y: usize, out: &mut [u8; W]) {
        let v = &self.io.v;
        let mem = |at: usize| self.mem[VRAM + (at & 0x3FFF)];
        let names = (v[2] as usize & 15) << 10;
        let (row, r) = (y >> 3, y & 7);
        let two = |bits: u8, c: u8, o: &mut [u8]| for (k, o) in o.iter_mut().enumerate() { *o = if bits << k & 0x80 != 0 { c >> 4 } else { c & 15 }; };
        if v[1] & 0x10 != 0 {
            for k in 0..40 { let t = mem(names + row * 40 + k) as usize; two(mem(((v[4] as usize & 7) << 11) + t * 8 + r), v[7], &mut out[8 + k * 6..14 + k * 6]); }
            return;
        }
        for k in 0..32 {
            let t = mem(names + row * 32 + k) as usize;
            let o = &mut out[k * 8..k * 8 + 8];
            if v[1] & 8 != 0 { let c = mem(((v[4] as usize & 7) << 11) + t * 8 + (y >> 2 & 7)); o[..4].fill(c >> 4); o[4..].fill(c & 15); }
            else if v[0] & 2 != 0 {
                let at = (t | (row & 0x18) << 5) * 8 + r;
                two(mem((v[4] as usize & 4) << 11 | at & ((v[4] as usize & 3) << 11 | 0x7FF)), mem((v[3] as usize & 0x80) << 6 | at & ((v[3] as usize & 0x7F) << 6 | 0x3F)), o);
            }
            else { two(mem(((v[4] as usize & 7) << 11) + t * 8 + r), mem(((v[3] as usize) << 6) + (t >> 3)), o); }
        }
    }
    fn old_sprites(&mut self, y: usize, out: &mut [u8; W]) {
        let v = self.io.v;
        let zoom = v[1] as usize & 1;
        let big = v[1] & 2 != 0;
        let h = (if big { 16 } else { 8 }) << zoom;
        let table = (v[5] as usize & 0x7F) << 7;
        let mut used = [false; W];
        let mut n = 0;
        for k in 0..32 {
            let s: [u8; 4] = self.mem[VRAM + table + k * 4..VRAM + table + k * 4 + 4].try_into().unwrap();
            if s[0] == 0xD0 { break; }
            let line = (y + 255 - s[0] as usize) & 255;
            if line >= h { continue; }
            n += 1;
            if n == 5 { self.io.status = self.io.status & 0xE0 | OVERFLOW | k as u8; }
            if n > 4 && !self.all { break; }
            let at = VRAM + ((v[6] as usize & 7) << 11) + (s[2] as usize & if big { 0xFC } else { 0xFF }) * 8 + (line >> zoom);
            let bits = (self.mem[at] as u32) << 8 | if big { self.mem[at + 16] as u32 } else { 0 };
            let x = s[1] as i32 - if s[3] & 0x80 != 0 { 32 } else { 0 };
            for i in 0..h {
                let p = x + i as i32;
                if bits >> (15 - (i >> zoom)) & 1 == 0 || !(0..W as i32).contains(&p) { continue; }
                if used[p as usize] { if n <= 4 { self.io.status |= COLLISION; } continue; }
                used[p as usize] = true;
                out[p as usize] = s[3] & 15;
            }
        }
    }
}
