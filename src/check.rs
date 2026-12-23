//! A plain Z80, written apart from the translator, to compare native code against. Only built for tests.
use crate::{carts, sms::Console};

const S: u8 = 0x80; const Z: u8 = 0x40; const HF: u8 = 0x10; const P: u8 = 4; const N: u8 = 2; const C: u8 = 1; const YX: u8 = 0x28;
/// B C D E H L F A.
struct Plain { r: [u8; 8], alt: [u8; 8], ix: u16, iy: u16, sp: u16, pc: u16, i: u8, rr: u8, on: bool, iff2: bool, im: u8, halt: bool, t: u64, ram: Vec<u8>, rom: Vec<u8>, pad: u8 }
fn sz(v: u8) -> u8 { v & (S | YX) | if v == 0 { Z } else { 0 } }
fn even(v: u8) -> u8 { if v.count_ones() % 2 == 0 { P } else { 0 } }
fn bit(on: bool, f: u8) -> u8 { if on { f } else { 0 } }
impl Plain {
    fn peek(&self, a: u16) -> u8 { if a < 0xC000 { self.rom[a as usize] } else { self.ram[a as usize & 0x1FFF] } }
    fn rd(&mut self, a: u16) -> u8 { self.t += 3; self.peek(a) }
    fn wr(&mut self, a: u16, v: u8) { self.t += 3; if a >= 0xC000 { self.ram[a as usize & 0x1FFF] = v; } }
    fn imm(&mut self) -> u8 { let v = self.rd(self.pc); self.pc = self.pc.wrapping_add(1); v }
    fn imm16(&mut self) -> u16 { let l = self.imm() as u16; l | (self.imm() as u16) << 8 }
    fn fetch(&mut self) -> u8 { self.t += 1; self.rr = self.rr & 0x80 | self.rr.wrapping_add(1) & 0x7F; self.imm() }
    fn rd16(&mut self, a: u16) -> u16 { let l = self.rd(a) as u16; l | (self.rd(a.wrapping_add(1)) as u16) << 8 }
    fn wr16(&mut self, a: u16, v: u16) { self.wr(a, v as u8); self.wr(a.wrapping_add(1), (v >> 8) as u8); }
    fn push(&mut self, v: u16) { self.sp = self.sp.wrapping_sub(2); self.wr16(self.sp, v); }
    fn pop(&mut self) -> u16 { let v = self.rd16(self.sp); self.sp = self.sp.wrapping_add(2); v }
    fn two(&self, k: usize) -> u16 { (self.r[k * 2] as u16) << 8 | self.r[k * 2 + 1] as u16 }
    fn put(&mut self, k: usize, v: u16) { self.r[k * 2] = (v >> 8) as u8; self.r[k * 2 + 1] = v as u8; }
    fn hl(&self, x: u8) -> u16 { match x { 0 => self.two(2), 1 => self.ix, _ => self.iy } }
    fn set_hl(&mut self, x: u8, v: u16) { match x { 0 => self.put(2, v), 1 => self.ix = v, _ => self.iy = v } }
    fn rp(&self, k: u8, x: u8) -> u16 { match k { 2 => self.hl(x), 3 => self.sp, _ => self.two(k as usize) } }
    fn set_rp(&mut self, k: u8, x: u8, v: u16) { match k { 2 => self.set_hl(x, v), 3 => self.sp = v, _ => self.put(k as usize, v) } }
    fn reg(&self, k: u8, x: u8) -> u8 { match (k, x) { (4, 1..) => (self.hl(x) >> 8) as u8, (5, 1..) => self.hl(x) as u8, _ => self.r[k as usize] } }
    fn set_reg(&mut self, k: u8, x: u8, v: u8) { match (k, x) { (4, 1..) => self.set_hl(x, self.hl(x) & 0xFF | (v as u16) << 8), (5, 1..) => self.set_hl(x, self.hl(x) & 0xFF00 | v as u16), _ => self.r[k as usize] = v } }
    fn at(&mut self, x: u8, more: u64) -> u16 { if x == 0 { return self.hl(0); } let d = self.imm() as i8; self.t += more; self.hl(x).wrapping_add(d as u16) }
    fn cond(&self, c: u8) -> bool { (self.r[6] & [Z, C, P, S][c as usize >> 1] != 0) == (c & 1 != 0) }
    fn alu(&mut self, op: u8, v: u8) {
        let a = self.r[7];
        let c = (self.r[6] & C) as i32 * matches!(op, 1 | 3) as i32;
        let (res, f) = match op {
            0 | 1 => { let w = a as i32 + v as i32 + c; let r = w as u8; (r, sz(r) | (a ^ v ^ r) & HF | bit((a ^ r) & (v ^ r) & 0x80 != 0, P) | bit(w > 255, C)) }
            2 | 3 | 7 => { let w = a as i32 - v as i32 - c; let r = w as u8; (r, sz(r) | (a ^ v ^ r) & HF | bit((a ^ v) & (a ^ r) & 0x80 != 0, P) | N | bit(w < 0, C)) }
            4 => { let r = a & v; (r, sz(r) | even(r) | HF) }
            5 => { let r = a ^ v; (r, sz(r) | even(r)) }
            _ => { let r = a | v; (r, sz(r) | even(r)) }
        };
        if op == 7 { self.r[6] = f & !YX | v & YX; } else { (self.r[7], self.r[6]) = (res, f); }
    }
    fn bump(&mut self, v: u8, down: bool) -> u8 {
        let r = if down { v.wrapping_sub(1) } else { v.wrapping_add(1) };
        self.r[6] = self.r[6] & C | sz(r) | bit(if down { v & 15 == 0 } else { v & 15 == 15 }, HF) | bit(v == if down { 0x80 } else { 0x7F }, P) | bit(down, N);
        r
    }
    fn shift(&mut self, k: u8, v: u8) -> u8 {
        let c = self.r[6] & C;
        let (r, o) = match k { 0 => (v.rotate_left(1), v >> 7), 1 => (v.rotate_right(1), v & 1), 2 => (v << 1 | c, v >> 7), 3 => (v >> 1 | c << 7, v & 1), 4 => (v << 1, v >> 7), 5 => ((v as i8 >> 1) as u8, v & 1), 6 => (v << 1 | 1, v >> 7), _ => (v >> 1, v & 1) };
        self.r[6] = sz(r) | even(r) | o;
        r
    }
    fn port(&mut self, _p: u8) -> u8 { self.t += 4; self.pad }
    fn step(&mut self) {
        let mut x = 0;
        let mut op = self.fetch();
        // One prefix alone is an instruction here when another follows.
        if op == 0xDD || op == 0xFD {
            if matches!(self.peek(self.pc), 0xDD | 0xFD | 0xED) { return; }
            x = if op == 0xDD { 1 } else { 2 };
            op = self.fetch();
        }
        match op { 0xCB => return self.cb(x), 0xED => return self.ed(), _ => {} }
        let (hi, y, z) = (op >> 6, op >> 3 & 7, op & 7);
        match (hi, z) {
            (0, 0) => match y {
                0 => {}
                1 => self.r[6..8].swap_with_slice(&mut self.alt[6..8]),
                _ => { let go = match y { 2 => { self.t += 1; self.r[0] = self.r[0].wrapping_sub(1); self.r[0] != 0 } 3 => true, _ => self.cond(y - 4) }; let d = self.imm() as i8; if go { self.t += 5; self.pc = self.pc.wrapping_add(d as u16); } }
            },
            (0, 1) if y & 1 == 0 => { let v = self.imm16(); self.set_rp(y >> 1, x, v); }
            (0, 1) => { self.t += 7; let (a, b) = (self.hl(x), self.rp(y >> 1, x)); let w = a as u32 + b as u32; self.set_hl(x, w as u16); self.r[6] = self.r[6] & (S | Z | P) | (w >> 8) as u8 & YX | ((a ^ b ^ w as u16) >> 8) as u8 & HF | bit(w > 0xFFFF, C); }
            (0, 2) => match y {
                0 | 2 => self.wr(self.two(y as usize >> 1), self.r[7]),
                1 | 3 => self.r[7] = self.rd(self.two(y as usize >> 1)),
                4 => { let a = self.imm16(); self.wr16(a, self.hl(x)); }
                5 => { let a = self.imm16(); let v = self.rd16(a); self.set_hl(x, v); }
                6 => { let a = self.imm16(); self.wr(a, self.r[7]); }
                _ => { let a = self.imm16(); self.r[7] = self.rd(a); }
            },
            (0, 3) => { self.t += 2; let v = self.rp(y >> 1, x); self.set_rp(y >> 1, x, if y & 1 == 0 { v.wrapping_add(1) } else { v.wrapping_sub(1) }); }
            (0, 4 | 5) => if y == 6 { let a = self.at(x, 5); let v = self.rd(a); self.t += 1; let r = self.bump(v, z == 5); self.wr(a, r); } else { let v = self.reg(y, x); let r = self.bump(v, z == 5); self.set_reg(y, x, r); },
            (0, 6) => if y == 6 { let a = self.at(x, 0); let v = self.imm(); if x > 0 { self.t += 2; } self.wr(a, v); } else { let v = self.imm(); self.set_reg(y, x, v); },
            (0, _) => {
                let (a, f) = (self.r[7], self.r[6]);
                match y {
                    0..=3 => { let r = self.shift(y, a); self.r[7] = r; self.r[6] = f & (S | Z | P) | r & YX | self.r[6] & C; }
                    4 => {
                        let mut d = 0;
                        if f & HF != 0 || a & 15 > 9 { d = 6; }
                        if f & C != 0 || a > 0x99 { d |= 0x60; }
                        let r = if f & N != 0 { a.wrapping_sub(d) } else { a.wrapping_add(d) };
                        self.r[7] = r; self.r[6] = sz(r) | even(r) | (a ^ r) & HF | f & N | bit(d >= 0x60, C);
                    }
                    5 => { self.r[7] = !a; self.r[6] = f & (S | Z | P | C) | !a & YX | HF | N; }
                    6 => self.r[6] = f & (S | Z | P) | a & YX | C,
                    _ => self.r[6] = f & (S | Z | P) | a & YX | bit(f & C != 0, HF) | bit(f & C == 0, C),
                }
            }
            (1, 6) if y == 6 => self.halt = true,
            (1, _) => if z == 6 { let a = self.at(x, 5); let v = self.rd(a); self.r[y as usize] = v; } else if y == 6 { let a = self.at(x, 5); self.wr(a, self.r[z as usize]); } else { let v = self.reg(z, x); self.set_reg(y, x, v); },
            (2, _) => { let v = if z == 6 { let a = self.at(x, 5); self.rd(a) } else { self.reg(z, x) }; self.alu(y, v); }
            (_, 0) => { self.t += 1; if self.cond(y) { self.pc = self.pop(); } }
            (_, 1) if y & 1 == 0 => { let v = self.pop(); if y == 6 { self.r[7] = (v >> 8) as u8; self.r[6] = v as u8; } else { self.set_rp(y >> 1, x, v); } }
            (_, 1) => match y { 1 => self.pc = self.pop(), 3 => { let (a, b) = (self.r, self.alt); self.r[..6].copy_from_slice(&b[..6]); self.alt[..6].copy_from_slice(&a[..6]); } 5 => self.pc = self.hl(x), _ => { self.t += 2; self.sp = self.hl(x); } },
            (_, 2) => { let a = self.imm16(); if self.cond(y) { self.pc = a; } }
            (_, 3) => match y {
                0 => self.pc = self.imm16(),
                2 => { let p = self.imm(); self.t += 4; let _ = p; }
                3 => { let p = self.imm(); self.r[7] = self.port(p); }
                4 => { self.t += 3; let v = self.rd16(self.sp); self.wr16(self.sp, self.hl(x)); self.set_hl(x, v); }
                5 => { let (a, b) = (self.two(1), self.two(2)); self.put(1, b); self.put(2, a); }
                6 => (self.on, self.iff2) = (false, false),
                _ => (self.on, self.iff2) = (true, true),
            },
            (_, 4) => { let a = self.imm16(); if self.cond(y) { self.t += 1; self.push(self.pc); self.pc = a; } }
            (_, 5) if y & 1 == 0 => { self.t += 1; let v = if y == 6 { (self.r[7] as u16) << 8 | self.r[6] as u16 } else { self.rp(y >> 1, x) }; self.push(v); }
            (_, 5) => { let a = self.imm16(); self.t += 1; self.push(self.pc); self.pc = a; }
            (_, 6) => { let v = self.imm(); self.alu(y, v); }
            _ => { self.t += 1; self.push(self.pc); self.pc = y as u16 * 8; }
        }
    }
    fn cb(&mut self, x: u8) {
        let mut a = self.hl(0);
        let op = if x > 0 { a = self.at(x, 0); self.t += 2; self.imm() } else { self.fetch() };
        let (y, z) = (op >> 3 & 7, op & 7);
        let mem = x > 0 || z == 6;
        let v = if mem { self.t += 1; self.rd(a) } else { self.r[z as usize] };
        let r = match op >> 6 {
            0 => self.shift(y, v),
            1 => {
                let r = v & 1 << y;
                self.r[6] = self.r[6] & C | HF | r & S | bit(r == 0, Z | P) | if mem { (a >> 8) as u8 } else { v } & YX;
                return;
            }
            2 => v & !(1 << y),
            _ => v | 1 << y,
        };
        if mem { self.wr(a, r); }
        if z != 6 { self.r[z as usize] = r; }
    }
    fn ed(&mut self) {
        let op = self.fetch();
        let (y, z) = (op >> 3 & 7, op & 7);
        match op {
            0x40..=0x7F => match z {
                0 => { let v = self.port(self.r[1]); if y != 6 { self.r[y as usize] = v; } self.r[6] = self.r[6] & C | sz(v) | even(v); }
                1 => self.t += 4,
                2 => {
                    self.t += 7;
                    let (a, b, c) = (self.two(2) as i32, self.rp(y >> 1, 0) as i32, (self.r[6] & C) as i32);
                    let w = if y & 1 == 0 { a - b - c } else { a + b + c };
                    let r = w as u16;
                    let over = if y & 1 == 0 { (a ^ b) & (a ^ w) } else { (a ^ w) & (b ^ w) } & 0x8000 != 0;
                    self.put(2, r);
                    self.r[6] = (r >> 8) as u8 & (S | YX) | bit(r == 0, Z) | ((a ^ b ^ w) >> 8) as u8 & HF | bit(over, P) | bit(y & 1 == 0, N) | bit(w & 0x10000 != 0, C);
                }
                3 => { let a = self.imm16(); if y & 1 == 0 { let v = self.rp(y >> 1, 0); self.wr16(a, v); } else { let v = self.rd16(a); self.set_rp(y >> 1, 0, v); } }
                4 => { let a = std::mem::take(&mut self.r[7]); self.alu(2, a); }
                5 => { self.pc = self.pop(); self.on = self.iff2; }
                6 => self.im = [0, 0, 1, 2][y as usize & 3],
                _ => match y {
                    0 => { self.t += 1; self.i = self.r[7]; }
                    1 => { self.t += 1; self.rr = self.r[7]; }
                    2 | 3 => { self.t += 1; let v = if y == 2 { self.i } else { self.rr }; self.r[7] = v; self.r[6] = self.r[6] & C | sz(v) | bit(self.iff2, P); }
                    4 | 5 => {
                        let h = self.two(2); let v = self.rd(h); self.t += 4;
                        let a = self.r[7];
                        let (m, r) = if y == 4 { (a << 4 | v >> 4, a & 0xF0 | v & 15) } else { (v << 4 | a & 15, a & 0xF0 | v >> 4) };
                        self.wr(h, m); self.r[7] = r; self.r[6] = self.r[6] & C | sz(r) | even(r);
                    }
                    _ => {}
                },
            },
            0xA0..=0xBF if z < 4 => {
                let by = if y & 1 == 0 { 1u16 } else { 0xFFFF };
                let (hl, bc) = (self.two(2), self.two(0));
                self.put(2, hl.wrapping_add(by));
                let more = match z {
                    0 => { let v = self.rd(hl); let de = self.two(1); self.wr(de, v); self.t += 2; self.put(1, de.wrapping_add(by)); self.put(0, bc.wrapping_sub(1)); let n = v.wrapping_add(self.r[7]); self.r[6] = self.r[6] & (S | Z | C) | n & 8 | bit(n & 2 != 0, 0x20) | bit(bc != 1, P); bc != 1 }
                    1 => { let v = self.rd(hl); self.t += 5; self.put(0, bc.wrapping_sub(1)); let a = self.r[7]; let d = a.wrapping_sub(v); let h = a & 15 < v & 15; let n = d.wrapping_sub(h as u8); self.r[6] = self.r[6] & C | d & S | bit(d == 0, Z) | bit(h, HF) | n & 8 | bit(n & 2 != 0, 0x20) | bit(bc != 1, P) | N; bc != 1 && d != 0 }
                    _ => {
                        self.t += 1;
                        let (v, k) = if z == 2 { let v = self.port(bc as u8); self.wr(hl, v); (v, (bc as u8).wrapping_add(by as u8)) } else { self.t += 4; (self.rd(hl), self.r[5]) };
                        self.r[0] = self.r[0].wrapping_sub(1);
                        let (b, w) = (self.r[0], v as u16 + k as u16);
                        self.r[6] = sz(b) | bit(w > 255, HF | C) | even(w as u8 & 7 ^ b) | bit(v & 0x80 != 0, N);
                        b != 0
                    }
                };
                if y & 2 != 0 && more { self.t += 5; self.pc = self.pc.wrapping_sub(2); }
            }
            _ => {}
        }
    }
}

struct Dice(u64);
impl Dice { fn next(&mut self) -> u32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 20) as u32 } }

/// Random programs, one instruction at a time (`one`) or by whole blocks.
fn compare(one: bool, seed: u64, turns: u32) {
    let mut dice = Dice(seed);
    let mut rom: Vec<u8> = (0..0xC000).map(|_| dice.next() as u8).collect();
    // Ports: only the first pad, which always answers the same.
    let tame = |m: &mut [u8]| for k in 0..m.len() - 1 { if matches!(m[k], 0xD3 | 0xDB) { m[k + 1] = 0xDC; } };
    tame(&mut rom);
    let kind = carts::Kind { chip: carts::Chip::None, plug: carts::Plug::Pads, fm: false, glasses: false, pal: false, japan: false, bios: false, gun: 42 };
    let mut c = Console::new(rom.clone(), kind).unwrap();
    c.fm = false;
    for turn in 0..turns {
        let mut ram: Vec<u8> = (0..0x2000).map(|_| dice.next() as u8).collect();
        // The same instruction set twice as often behind each prefix.
        for k in 0..ram.len() { if dice.next() % 6 == 0 { ram[k] = [0xDD, 0xFD, 0xED, 0xCB, 0x10, 0x20][dice.next() as usize % 6]; } }
        tame(&mut ram);
        let near = |dice: &mut Dice| if dice.next() % 4 == 0 { dice.next() as u16 } else { 0xC000 | dice.next() as u16 & 0x3FFF };
        let mut p = Plain { r: [0; 8], alt: [0; 8], ix: near(&mut dice), iy: near(&mut dice), sp: near(&mut dice), pc: if dice.next() % 3 == 0 { dice.next() as u16 % 0xBF00 } else { 0xC000 + dice.next() as u16 % 0x1F00 }, i: dice.next() as u8, rr: dice.next() as u8, on: false, iff2: dice.next() & 1 != 0, im: 1, halt: false, t: 0, ram, rom: rom.clone(), pad: 0xFF };
        for k in 0..3 { p.put(k, near(&mut dice)); }
        for k in 6..8 { p.r[k] = dice.next() as u8; }
        for k in 0..8 { p.alt[k] = dice.next() as u8; }
        p.r[1] = 0xDC;
        c.jit.flush(); c.marks.fill(0); c.io.sockets = 0xFF;
        c.mem[..0x2000].copy_from_slice(&p.ram);
        let order = |r: &[u8; 8]| [r[1], r[0], r[3], r[2], r[5], r[4], 0, 0];
        let start = 1_000_000 * (turn as u64 + 1);
        p.t = start;
        { let q = &mut c.cpu; (q.r, q.r2) = (order(&p.r), order(&p.alt)); (q.a, q.f, q.c, q.a2, q.f2, q.c2) = (p.r[7], p.r[6], p.r[6] & 1, p.alt[7], p.alt[6], p.alt[6] & 1); (q.ix, q.iy, q.sp, q.i, q.im, q.ime, q.iff2, q.halt) = (p.ix, p.iy, p.sp, p.i, 1, 0, p.iff2 as u8, 0); q.count = p.rr as u32; q.r7 = p.rr; q.cyc = start; q.key = p.pc as u32 | q.banks[p.pc as usize >> 10]; }
        let mut trail = vec![];
        for _ in 0..if one { 24 } else { 12 } {
            // A port other than DC would tell of things the plain one ignores.
            let io = |p: &Plain| { let k = p.pc.wrapping_add(matches!(p.peek(p.pc), 0xDD | 0xFD) as u16); let (op, n) = (p.peek(k), p.peek(k.wrapping_add(1))); op == 0xED && (n & 0xC6 == 0x40 || n & 0xE6 == 0xA2) && p.r[1] != 0xDC || matches!(op, 0xD3 | 0xDB) && n != 0xDC };
            if io(&p) || p.halt { break; }
            let far = if one { 1 } else { 40 + dice.next() as u64 % 300 };
            let goal = c.cpu.cyc + far;
            let mut stop = false;
            c.hop(goal, one);
            trail.push((p.pc, [0, 1, 2, 3].map(|k| p.peek(p.pc.wrapping_add(k)))));
            loop { if p.t >= c.cpu.cyc || p.halt { break; } if io(&p) { stop = true; break; } p.step(); }
            if stop { break; }
            let q = &c.cpu;
            let own = (q.r, q.a, q.c * one as u8, q.ix, q.iy, q.sp, q.key as u16, q.cyc, q.im, q.iff2 != 0, q.i, q.halt != 0);
            let his = (order(&p.r), p.r[7], p.r[6] & one as u8, p.ix, p.iy, p.sp, p.pc, p.t, p.im, p.iff2, p.i, p.halt);
            let own2 = (q.r2, q.a2, q.c2 * one as u8, q.ime != 0, (q.count as u8 & 0x7F) | q.r7 & 0x80);
            let his2 = (order(&p.alt), p.alt[7], p.alt[6] & one as u8, p.on, p.rr);
            let show = || format!("tour {turn}, {}\n natif {own:X?} {own2:X?} F {:02X}\n simple {his:X?} {his2:X?} F {:02X}\n {:X?}", if one { "pas" } else { "blocs" }, q.f, p.r[6], &trail[trail.len().saturating_sub(4)..]);
            assert!(own == his && own2 == his2, "{}", show());
            // Between blocks, flags that the code ahead replaces are not worked out.
            assert!(!one || (q.f ^ p.r[6]) & 0xFE == 0, "{}", show());
            if let Some(k) = (0..0x2000).find(|&k| c.mem[k] != p.ram[k]) { panic!("memoire {k:X}: {}", show()); }
            // Rewritten while it ran: flags were left out for the code that was there.
            if !one && c.cpu.next == 0 { break; }
        }
    }
}
#[test]
fn one_by_one() { std::thread::scope(|s| for k in 1..5u64 { s.spawn(move || compare(true, k.wrapping_mul(0x9E37_79B9_7F4A_7C15), 20_000)); }); }
#[test]
fn by_blocks() { std::thread::scope(|s| for k in 5..13u64 { s.spawn(move || compare(false, k.wrapping_mul(0x9E37_79B9_7F4A_7C15), 6_000)); }); }
