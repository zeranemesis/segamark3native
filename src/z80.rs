//! The Z80 to x86-64.
//! Time is exact to the instruction: a block that would run past the next event is replaced by its instructions one by one.
use crate::{asm::*, jit::{Jit, MARKS}, sms::Sms};
use std::mem::offset_of;

/// Key: address, page of 8K of the cartridge from bit 16, then this: a single instruction.
pub const STEP: u32 = 1 << 31;
/// Among the places to translate: in a bank only known while playing.
pub const ELSEWHERE: u32 = 1 << 30;
/// Pages of 1K, to read then to write: what to add to an address, or 0 for what is no plain memory.
#[repr(C)]
pub struct Map { pub rd: [usize; 64], pub wr: [usize; 64] }

/// Registers. The carry lives alone in `c`: bit 0 of `f` means nothing.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Cpu {
    pub cyc: u64, pub next: u64, pub key: u32,
    /// Instructions fetched, for the register R.
    pub count: u32,
    /// C B E D L H, then the other set.
    pub r: [u8; 8], pub r2: [u8; 8],
    pub a: u8, pub f: u8, pub c: u8, pad: u8, pub a2: u8, pub f2: u8, pub c2: u8, pad2: u8,
    pub ix: u16, pub iy: u16, pub sp: u16,
    /// 2: enabled after the next instruction.
    pub ime: u8, pub iff2: u8, pub im: u8, pub halt: u8, pub i: u8, pub r7: u8,
    /// A register that changes with time was read: the loop doing it is no idle one.
    pub timed: u32,
    /// What a key adds to an address, for each 1K.
    pub banks: [u32; 64],
}
const CYC: i32 = offset_of!(Cpu, cyc) as i32; const NEXT: i32 = offset_of!(Cpu, next) as i32; const KEY: i32 = offset_of!(Cpu, key) as i32; const COUNT: i32 = offset_of!(Cpu, count) as i32;
const REGS: i32 = offset_of!(Cpu, r) as i32; const REGS2: i32 = offset_of!(Cpu, r2) as i32; const AF2: i32 = offset_of!(Cpu, a2) as i32;
const F: Rm = At(RBX, offset_of!(Cpu, f) as i32); const CY: Rm = At(RBX, offset_of!(Cpu, c) as i32); const A: Rm = At(RBX, offset_of!(Cpu, a) as i32);
const SP: Rm = At(RBX, offset_of!(Cpu, sp) as i32); const IME: Rm = At(RBX, offset_of!(Cpu, ime) as i32); const IFF2: Rm = At(RBX, offset_of!(Cpu, iff2) as i32);
const IM: Rm = At(RBX, offset_of!(Cpu, im) as i32); const HALT: Rm = At(RBX, offset_of!(Cpu, halt) as i32); const IR: Rm = At(RBX, offset_of!(Cpu, i) as i32); const R7: Rm = At(RBX, offset_of!(Cpu, r7) as i32);
const BANKS: i32 = offset_of!(Cpu, banks) as i32;
pub const KEY_AT: i32 = KEY; pub const CYC_AT: i32 = CYC;
/// B C D E H L (HL) A.
const fn r8(r: u8) -> Rm { match r { 7 => A, _ => At(RBX, REGS + [1, 0, 3, 2, 5, 4][r as usize]) } }
const BC: Rm = At(RBX, REGS); const DE: Rm = At(RBX, REGS + 2); const HL: Rm = At(RBX, REGS + 4);

impl Cpu {
    pub fn pair(&self, k: usize) -> u16 { u16::from_le_bytes([self.r[k * 2], self.r[k * 2 + 1]]) }
    fn put(&mut self, k: usize, v: u16) { self.r[k * 2..k * 2 + 2].copy_from_slice(&v.to_le_bytes()); }
}

const fn even(v: u8) -> u8 { if v.count_ones() & 1 == 0 { FP } else { 0 } }

extern "win64" fn write_slow(m: &mut Sms, at: u32, v: u32) { m.write(at as u16, v as u8); }
extern "win64" fn output(m: &mut Sms, port: u32, v: u32) { m.output(port as u8, v as u8); }
extern "win64" fn input(m: &mut Sms, port: u32) -> u32 { m.input(port as u8) as u32 }
extern "win64" fn changed(m: &mut Sms, host: usize) { let at = host - m.mem.as_ptr() as usize; m.rewritten(at); }
/// The banks may be others by now.
extern "win64" fn leave_at(m: &mut Sms, at: usize) {
    let (to, late, count) = m.jit.resume(at);
    let c = &mut m.cpu;
    c.key = to & 0xFFFF | c.banks[to as usize >> 10 & 63];
    c.cyc += late as u64;
    c.count = c.count.wrapping_add(count as u32);
}
/// A loop that only waits is run at once until just before the next event.
extern "win64" fn idle(m: &mut Sms, turn: u32, count: u32) {
    let c = &mut m.cpu;
    if c.timed == 0 && c.next > c.cyc { let n = (c.next - c.cyc - 1) / turn as u64; c.cyc += n * turn as u64; c.count = c.count.wrapping_add(n as u32 * count); }
    c.timed = 0;
}
extern "win64" fn stale(m: &mut Sms) { let k = m.cpu.key; m.jit.drop_key(k); m.jit.drop_key(k | STEP); }
extern "win64" fn daa(c: &mut Cpu) {
    let (a, mut add) = (c.a, 0);
    if c.f & FH != 0 || a & 15 > 9 { add |= 6; }
    if c.c != 0 || a > 0x99 { add |= 0x60; }
    c.c = (add >= 0x60) as u8;
    c.a = if c.f & FN != 0 { a.wrapping_sub(add) } else { a.wrapping_add(add) };
    c.f = c.a & (FS | FY | FX) | (c.a == 0) as u8 * FZ | (a ^ c.a) & FH | even(c.a) | c.f & FN;
}
/// Flags of the input and output that count: `v` went through, `k` is what is added to it.
fn passed(c: &mut Cpu, v: u8, k: u8) {
    let b = c.r[1];
    let sum = v as u16 + k as u16;
    c.c = (sum > 255) as u8;
    c.f = b & (FS | FY | FX) | (b == 0) as u8 * FZ | (sum > 255) as u8 * FH | even(sum as u8 & 7 ^ b) | v >> 6 & FN;
}
/// One of the sixteen instructions that move blocks, all its turns that fit before the next event. Returns the address that follows.
/// Its first turn is already counted.
extern "win64" fn block(m: &mut Sms, op: u32, at: u32) -> u32 {
    let again = op & 0x10 != 0;
    let step = at & STEP != 0;
    let by = if op & 8 == 0 { 1u16 } else { 0xFFFF };
    loop {
        let (bc, hl) = (m.cpu.pair(0), m.cpu.pair(2));
        let more = match op & 3 {
            0 => {
                let de = m.cpu.pair(1);
                let v = m.peek(hl);
                m.cpu.put(0, bc.wrapping_sub(1)); m.cpu.put(1, de.wrapping_add(by)); m.cpu.put(2, hl.wrapping_add(by));
                let n = v.wrapping_add(m.cpu.a);
                m.cpu.f = m.cpu.f & (FS | FZ) | n & FX | n << 4 & FY | (bc != 1) as u8 * FP;
                m.write(de, v);
                bc != 1
            }
            1 => {
                let v = m.peek(hl);
                m.cpu.put(0, bc.wrapping_sub(1)); m.cpu.put(2, hl.wrapping_add(by));
                let a = m.cpu.a;
                let d = a.wrapping_sub(v);
                let h = (a ^ v ^ d) & FH;
                let n = d.wrapping_sub(h >> 4);
                m.cpu.f = d & FS | (d == 0) as u8 * FZ | h | n & FX | n << 4 & FY | (bc != 1) as u8 * FP | FN;
                bc != 1 && d != 0
            }
            2 => {
                let v = m.input(bc as u8);
                m.cpu.r[1] = m.cpu.r[1].wrapping_sub(1); m.cpu.put(2, hl.wrapping_add(by));
                passed(&mut m.cpu, v, (bc as u8).wrapping_add(by as u8));
                m.write(hl, v);
                m.cpu.r[1] != 0
            }
            _ => {
                let v = m.peek(hl);
                m.cpu.r[1] = m.cpu.r[1].wrapping_sub(1); m.cpu.put(2, hl.wrapping_add(by));
                let h = m.cpu.r[4]; passed(&mut m.cpu, v, h);
                m.output(bc as u8, v);
                m.cpu.r[1] != 0
            }
        };
        if !again || !more { return at + 2 & 0xFFFF; }
        m.cpu.cyc += 5;
        // The next turn must fit; what was written may be this very instruction.
        if step || m.cpu.cyc + 21 > m.cpu.next { return at & 0xFFFF; }
        m.cpu.cyc += 16;
        m.cpu.count = m.cpu.count.wrapping_add(2);
    }
}

/// Shared routines: address in ESI, which is kept; result in EAX, value written in EDI.
#[derive(Clone, Copy)]
pub struct Bus { rd16: usize, wr8: usize, wr16: usize, wr16_leave: usize, input: usize, output: usize, stale: usize,
    /// The memory of the console is at C000, not the one of the cartridge.
    pub plain: bool }
impl Bus {
    pub fn new(j: &mut Jit) -> Bus {
        const WR: i32 = 64 * 8;
        let marks = MARKS as i32;
        let far = |a: &mut Asm, f: usize| { a.st(8, At(RBX, CYC), R12); a.mov(8, RCX, RBP); a.alui(SUB, 8, R(RSP), 40); a.call_far(f); a.alui(ADD, 8, R(RSP), 40); a.ld(8, R12, At(RBX, CYC)); };
        let exit = j.exit;
        // Back to the block, unless it must be left right here: its return address tells where it was.
        let back = |a: &mut Asm| {
            a.alui(CMP, 8, At(RBX, NEXT), 0);
            let stop = a.jcc(Z);
            a.ret();
            a.land(stop);
            a.pop(RDX); a.st(8, At(RBX, CYC), R12); a.mov(8, RCX, RBP); a.call_far(leave_at as usize); a.ld(8, R12, At(RBX, CYC)); a.jmp_to(exit);
        };
        let input = j.shared(|a| { a.mov(4, RDX, RSI); far(a, input as usize); a.ret(); });
        let output = j.shared(|a| { a.mov(4, RDX, RSI); a.mov(4, R8, RDI); far(a, output as usize); back(a); });
        let slow8 = j.shared(|a| { a.mov(4, RDX, RSI); a.mov(4, R8, RDI); far(a, write_slow as usize); back(a); });
        // Host address in RAX: what was written there was code.
        let code = j.shared(|a| { a.mov(8, RDX, RAX); far(a, changed as usize); back(a); });
        let page = |a: &mut Asm| { a.mov(4, RCX, RSI); a.sh(SHR, 4, R(RCX), 10); };
        let split = |a: &mut Asm| { a.lea(4, RCX, At(RSI, 1)); a.testi(4, R(RCX), 0x3FF); a.jcc(Z) };
        let rd16 = j.shared(|a| {
            let two = split(a);
            page(a); a.ld(8, RAX, Ix(R13, RCX, 3, 0)); a.ld(2, RAX, Ix(RAX, RSI, 0, 0)); a.ret();
            a.land(two);
            page(a); a.ld(8, RAX, Ix(R13, RCX, 3, 0)); a.ld(1, RDX, Ix(RAX, RSI, 0, 0));
            a.alui(ADD, 4, R(RSI), 1); a.ld(2, RSI, R(RSI));
            page(a); a.ld(8, RAX, Ix(R13, RCX, 3, 0)); a.ld(1, RAX, Ix(RAX, RSI, 0, 0));
            a.sh(SHL, 4, R(RAX), 8); a.alu(OR, 4, RAX, R(RDX)); a.ret();
        });
        let wr8 = j.shared(|a| {
            page(a); a.ld(8, RAX, Ix(R13, RCX, 3, WR)); a.test(8, RAX, RAX); a.jcc_to(Z, slow8);
            a.lea(8, RAX, Ix(RAX, RSI, 0, 0));
            a.st(1, At(RAX, 0), RDI); a.alui(CMP, 1, At(RAX, marks), 0); a.jcc_to(NZ, code);
            a.ret();
        });
        // For the stack: nothing there makes a block leave but its own rewriting, seen a little later.
        let mut both = |leave: bool| j.shared(|a| {
            let two = split(a);
            page(a); a.ld(8, RAX, Ix(R13, RCX, 3, WR)); a.test(8, RAX, RAX);
            let slow = a.jcc(Z);
            a.alui(CMP, 2, Ix(RAX, RSI, 0, marks), 0);
            let marked = a.jcc(NZ);
            a.st(2, Ix(RAX, RSI, 0, 0), RDI); a.ret();
            a.land(two); a.land(slow); a.land(marked);
            a.push(RSI); a.push(RDI); a.alui(SUB, 8, R(RSP), 8);
            a.ld(1, RDI, R(RDI));
            for high in [false, true] {
                if high { a.ld(4, RSI, At(RSP, 16)); a.alui(ADD, 4, R(RSI), 1); a.ld(2, RSI, R(RSI)); a.ld(4, RDI, At(RSP, 8)); a.sh(SHR, 4, R(RDI), 8); a.ld(1, RDI, R(RDI)); }
                a.mov(4, RDX, RSI); a.mov(4, R8, RDI);
                a.st(8, At(RBX, CYC), R12); a.mov(8, RCX, RBP); a.alui(SUB, 8, R(RSP), 32); a.call_far(write_slow as usize); a.alui(ADD, 8, R(RSP), 32);
            }
            a.ld(8, R12, At(RBX, CYC));
            a.alui(ADD, 8, R(RSP), 8); a.pop(RDI); a.pop(RSI);
            if leave { back(a); } else { a.ret(); }
        });
        let (wr16, wr16_leave) = (both(false), both(true));
        let stale = j.shared(|a| { a.st(8, At(RBX, CYC), R12); a.mov(8, RCX, RBP); a.call_far(stale as usize); a.jmp_to(exit); });
        Bus { rd16, wr8, wr16, wr16_leave, input, output, stale, plain: true }
    }
}

pub const FS: u8 = 0x80; pub const FZ: u8 = 0x40; pub const FY: u8 = 0x20; pub const FH: u8 = 0x10; pub const FX: u8 = 8; pub const FP: u8 = 4; pub const FN: u8 = 2; const FC: u8 = 1;
const YX: u8 = FY | FX;
/// What may still be read once the code that follows is unknown. Nobody looks at the two unofficial flags after a jump.
const AFTER: u8 = if cfg!(test) { 0xFF } else { !YX };

/// `set`: 0, or CB, ED. `ix`: 0 for HL, 1 for IX, 2 for IY. `d`: its distance.
#[derive(Clone, Copy)]
struct Ins { at: u16, set: u8, ix: u8, op: u8, d: i8, n: u16, len: u8, fetch: u8 }
fn decode(at: u16, code: &dyn Fn(u16) -> u8) -> Ins {
    let mut i = Ins { at, set: 0, ix: 0, op: code(at), d: 0, n: 0, len: 1, fetch: 1 };
    let take = |i: &mut Ins| { let v = code(at.wrapping_add(i.len as u16)); i.len += 1; v };
    if matches!(i.op, 0xDD | 0xFD) {
        // A prefix before another one does nothing.
        if matches!(code(at.wrapping_add(1)), 0xDD | 0xFD | 0xED) { i.op = 0; return i; }
        i.ix = if i.op == 0xDD { 1 } else { 2 };
        i.op = take(&mut i);
        i.fetch = 2;
        if i.op == 0xCB { i.set = 0xCB; i.d = take(&mut i) as i8; i.op = take(&mut i); return i; }
        if memory(i.op) { i.d = take(&mut i) as i8; }
    } else if matches!(i.op, 0xCB | 0xED) {
        i.set = i.op;
        i.op = take(&mut i);
        i.fetch = 2;
        if i.set == 0xCB || i.op & 0xC7 != 0x43 { return i; }
        i.n = take(&mut i) as u16; i.n |= (take(&mut i) as u16) << 8;
        return i;
    }
    match i.op {
        0x06 | 0x0E | 0x16 | 0x1E | 0x26 | 0x2E | 0x36 | 0x3E | 0x10 | 0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xC6 | 0xCE | 0xD6 | 0xDE | 0xE6 | 0xEE | 0xF6 | 0xFE | 0xD3 | 0xDB => i.n = take(&mut i) as u16,
        0x01 | 0x11 | 0x21 | 0x31 | 0x22 | 0x2A | 0x32 | 0x3A | 0xC3 | 0xCD => { i.n = take(&mut i) as u16; i.n |= (take(&mut i) as u16) << 8; }
        op if op >= 0xC0 && matches!(op & 7, 2 | 4) => { i.n = take(&mut i) as u16; i.n |= (take(&mut i) as u16) << 8; }
        _ => {}
    }
    i
}
/// Does this instruction of the main set work on (HL)?
fn memory(op: u8) -> bool { matches!(op, 0x34..=0x36) || (0x40..0xC0).contains(&op) && op != 0x76 && (op & 7 == 6 || op & 0xF8 == 0x70) }

const TIME: [u8; 256] = [
    4, 10, 7, 6, 4, 4, 7, 4, 4, 11, 7, 6, 4, 4, 7, 4, 8, 10, 7, 6, 4, 4, 7, 4, 12, 11, 7, 6, 4, 4, 7, 4,
    7, 10, 16, 6, 4, 4, 7, 4, 7, 11, 16, 6, 4, 4, 7, 4, 7, 10, 13, 6, 11, 11, 10, 4, 7, 11, 13, 6, 4, 4, 7, 4,
    4, 4, 4, 4, 4, 4, 7, 4, 4, 4, 4, 4, 4, 4, 7, 4, 4, 4, 4, 4, 4, 4, 7, 4, 4, 4, 4, 4, 4, 4, 7, 4,
    4, 4, 4, 4, 4, 4, 7, 4, 4, 4, 4, 4, 4, 4, 7, 4, 7, 7, 7, 7, 7, 7, 4, 7, 4, 4, 4, 4, 4, 4, 7, 4,
    4, 4, 4, 4, 4, 4, 7, 4, 4, 4, 4, 4, 4, 4, 7, 4, 4, 4, 4, 4, 4, 4, 7, 4, 4, 4, 4, 4, 4, 4, 7, 4,
    4, 4, 4, 4, 4, 4, 7, 4, 4, 4, 4, 4, 4, 4, 7, 4, 4, 4, 4, 4, 4, 4, 7, 4, 4, 4, 4, 4, 4, 4, 7, 4,
    5, 10, 10, 10, 10, 11, 7, 11, 5, 10, 10, 0, 10, 17, 7, 11, 5, 10, 10, 11, 10, 11, 7, 11, 5, 4, 10, 11, 10, 0, 7, 11,
    5, 10, 10, 19, 10, 11, 7, 11, 5, 4, 10, 4, 10, 0, 7, 11, 5, 10, 10, 4, 10, 11, 7, 11, 5, 6, 10, 4, 10, 0, 7, 11];
/// Clocks of an instruction, and those more when it jumps.
fn time(i: &Ins) -> (u32, u32) {
    match i.set {
        0xCB => (match (i.ix > 0, i.op >> 6 == 1) { (true, true) => 20, (true, false) => 23, (false, bit) => if i.op & 7 != 6 { 8 } else if bit { 12 } else { 15 } }, 0),
        0xED => (match i.op { 0x40..=0x7F => match i.op & 7 { 0 | 1 => 12, 2 => 15, 3 => 20, 4 | 6 => 8, 5 => 14, _ => match i.op { 0x47 | 0x4F | 0x57 | 0x5F => 9, 0x67 | 0x6F => 18, _ => 8 } }, op if moves(op) => 16, _ => 8 }, if moves(i.op) && i.op & 0x10 != 0 { 5 } else { 0 }),
        _ => {
            let more = match i.op { 0x10 | 0x20 | 0x28 | 0x30 | 0x38 => 5, 0xC0 | 0xC8 | 0xD0 | 0xD8 | 0xE0 | 0xE8 | 0xF0 | 0xF8 => 6, op if op >= 0xC0 && op & 7 == 4 => 7, _ => 0 };
            (TIME[i.op as usize] as u32 + if i.ix == 0 { 0 } else if i.op == 0x36 { 9 } else if memory(i.op) { 12 } else { 4 }, more)
        }
    }
}
fn moves(op: u8) -> bool { op & 0xE4 == 0xA0 }

/// Flags needed, flags always replaced.
fn flags(i: &Ins) -> (u8, u8) {
    const ALL: u8 = 0xFF;
    const LOW: u8 = YX | FH | FN;
    match i.set {
        0xCB => match i.op { 0x10..=0x1F => (FC, ALL), 0..=0x3F => (0, ALL), 0x40..=0x7F => (0, !FC), _ => (0, 0) },
        0xED => match i.op {
            0x40..=0x7F => match i.op & 7 { 0 => (0, !FC), 2 => (FC, ALL), 4 => (0, ALL), _ => match i.op { 0x57 | 0x5F | 0x67 | 0x6F => (0, !FC), _ => (0, 0) } },
            op if moves(op) => match op & 3 { 0 => (FS | FZ, LOW | FP), 1 => (0, !FC), _ => (0, ALL) },
            _ => (0, 0),
        },
        _ => match i.op {
            0x20 | 0x28 | 0xC0 | 0xC2 | 0xC4 | 0xC8 | 0xCA | 0xCC => (FZ, 0),
            0x30 | 0x38 | 0xD0 | 0xD2 | 0xD4 | 0xD8 | 0xDA | 0xDC => (FC, 0),
            0xE0 | 0xE2 | 0xE4 | 0xE8 | 0xEA | 0xEC => (FP, 0),
            0xF0 | 0xF2 | 0xF4 | 0xF8 | 0xFA | 0xFC => (FS, 0),
            0x17 | 0x1F => (FC, LOW | FC), 0x07 | 0x0F => (0, LOW | FC),
            0x27 => (FN | FH | FC, ALL), 0x2F => (0, LOW), 0x37 => (0, LOW | FC), 0x3F => (FC, LOW | FC),
            0x09 | 0x19 | 0x29 | 0x39 => (0, LOW | FC),
            0x08 => (ALL, ALL), 0xF5 => (ALL, 0), 0xF1 => (0, ALL),
            0x88..=0x8F | 0x98..=0x9F | 0xCE | 0xDE => (FC, ALL),
            0x80..=0xBF | 0xC6 | 0xD6 | 0xE6 | 0xEE | 0xF6 | 0xFE => (0, ALL),
            op if op < 0x40 && matches!(op & 7, 4 | 5) => (0, !FC),
            _ => (0, 0),
        },
    }
}
/// Does the block stop here, whatever happens?
fn ends(i: &Ins) -> bool {
    match i.set { 0 => matches!(i.op, 0x18 | 0xC3 | 0xC9 | 0xE9 | 0xCD | 0x76 | 0xFB) || i.op & 0xC7 == 0xC7, 0xED => matches!(i.op, 0x45 | 0x4D | 0x55 | 0x5D | 0x65 | 0x6D | 0x75 | 0x7D) || moves(i.op) && i.op & 0x10 != 0, _ => false }
}
fn branches(i: &Ins) -> bool { i.set == 0 && (matches!(i.op, 0x10 | 0x20 | 0x28 | 0x30 | 0x38) || i.op >= 0xC0 && matches!(i.op & 7, 0 | 2 | 4)) }

/// What the host flags still say: none, or those of the last result. `carry`: the carry too; `parity`: P is a parity, not an overflow.
#[derive(Clone, Copy)]
struct Fresh { carry: bool, parity: bool }
struct Tr<'a> { /** Fetches since the start of the block. */ fetched: u32, a: &'a mut Asm, j: &'a mut Jit, b: Bus, out: &'a mut Vec<u32>, key: u32, i: Ins, late: u32, count: u32, live: u8, fresh: Option<Fresh>, edge: (u32, u32) }
/// Longest block, in instructions.
const LONG: usize = 32;

/// Writes the block at `key`, and returns the length read. `edge`: first and last address of what always goes together with the
/// start, for code that can never change; `banks`: what follows it now.
pub fn translate(b: Bus, j: &mut Jit, a: &mut Asm, key: u32, code: &dyn Fn(u16) -> u8, edge: Option<(u16, u16)>, banks: &[u32; 64], out: &mut Vec<u32>) -> u32 {
    let start = key as u16;
    let step = key & STEP != 0;
    let fixed = edge.is_some();
    let (low, top) = edge.unwrap_or((start & 0xFF00, start | 0xFF));
    let end = top as u32 + 1;
    let mut list = Vec::with_capacity(LONG);
    let mut at = start;
    loop {
        let i = decode(at, code);
        list.push(i);
        at = at.wrapping_add(i.len as u16);
        if step || ends(&i) || list.len() == LONG || at as u32 >= end || at < start { break; }
    }
    // Flags the code at `at` may look at.
    let wanted = |mut at: u16| {
        let (mut open, mut need) = (0xFF, 0);
        if fixed && !step && at >= low && at as u32 + 4 <= end {
            for _ in 0..6 {
                let i = decode(at, code);
                let (n, g) = flags(&i);
                need |= n & open;
                open &= !g;
                if open == 0 || ends(&i) || branches(&i) { break; }
                at = at.wrapping_add(i.len as u16);
                if at as u32 + 4 > end { break; }
            }
        }
        need | open & if step { 0xFF } else { AFTER }
    };
    let target = |i: &Ins| match (i.set, i.op) { (0, 0x10 | 0x18 | 0x20 | 0x28 | 0x30 | 0x38) => Some(i.at.wrapping_add(i.len as u16).wrapping_add(i.n as u8 as i8 as u16)), (0, 0xC3 | 0xCD) => Some(i.n), (0, op) if op >= 0xC0 && matches!(op & 7, 2 | 4) => Some(i.n), _ => None };
    let last = list[list.len() - 1];
    let mut live = vec![0; list.len() + 1];
    live[list.len()] = if ends(&last) && target(&last).is_some() { 0 } else if ends(&last) { if step { 0xFF } else { AFTER } } else { wanted(at) };
    for k in (0..list.len()).rev() {
        let i = &list[k];
        let (need, give) = flags(i);
        let side = if let Some(t) = target(i) { wanted(t) } else if branches(i) || ends(i) { if step { 0xFF } else { AFTER } } else { 0 };
        live[k + 1] |= side;
        live[k] = live[k + 1] & !give | need;
    }
    let exit = j.exit;
    // The end of the last instruction belongs to another bank.
    let astride = fixed && list.iter().map(|i| i.len as u32).sum::<u32>() + start as u32 > end;
    let mut x = Tr { fetched: 0, a, j, b, out, key, i: list[0], late: 0, count: 0, live: 0, fresh: None, edge: (low as u32, end) };
    if astride {
        let k = (end as usize >> 10) & 63;
        x.a.alui(CMP, 4, At(RBX, BANKS + k as i32 * 4), banks[k]);
        x.a.jcc_to(NZ, b.stale);
    }
    if step { x.a.alu(CMP, 8, R12, At(RBX, NEXT)); x.a.jcc_to(NC, exit); }
    else { let all: u32 = list.iter().map(|i| { let t = time(i); t.0 + t.1 }).sum(); x.a.lea(8, RAX, At(R12, all as i32)); x.a.alu(CMP, 8, RAX, At(RBX, NEXT)); x.a.jcc_to(7, exit); }
    let mut open = true;
    for (k, &i) in list.iter().enumerate() {
        x.i = i;
        x.live = live[k + 1];
        let wait = !step && target(&i) == Some(start) && waits(&list[..=k]);
        open = x.one(if wait { list[..=k].iter().map(|i| time(i).0).sum::<u32>() + time(&i).1 } else { 0 });
    }
    if open { x.link(at); }
    list.iter().map(|i| i.len as u32).sum()
}

/// Only looks at memory through registers that stay the same, and starts from nothing it left.
fn waits(list: &[Ins]) -> bool {
    let mut loaded = false;
    for i in &list[..list.len() - 1] {
        match (i.set, i.op) {
            (0, 0x3A | 0x0A | 0x1A | 0x7E | 0x3E | 0xDB | 0x78..=0x7D) => loaded = true,
            (0, 0xAF) => loaded = true,
            (0, 0x00 | 0x21) => {}
            (0xCB, op) if op >> 6 == 1 && (op & 7 != 7 || loaded) => {}
            (0, 0xE6 | 0xFE | 0xEE | 0xF6 | 0xA0..=0xBF) if loaded => {}
            (0, 0x07 | 0x0F) if loaded => {}
            (0, 0x20 | 0x28 | 0x30 | 0x38) => {}
            _ => return false,
        }
    }
    let l = &list[list.len() - 1];
    l.set == 0 && (matches!(l.op, 0x18 | 0x20 | 0x28 | 0x30 | 0x38 | 0xC3) || l.op >= 0xC0 && l.op & 7 == 2)
}

impl Tr<'_> {
    /// Time and count of what ran, before anything looks at them. Changes the host flags.
    fn settle(&mut self) {
        if self.late > 0 { self.a.lea(8, R12, At(R12, self.late as i32)); self.late = 0; }
        if self.count > 0 { self.a.alui(ADD, 4, At(RBX, COUNT), self.count); self.count = 0; }
    }
    fn step(&self) -> bool { self.key & STEP != 0 }
    fn link(&mut self, to: u16) {
        self.settle();
        let here = self.key & 0xFFFF;
        let t = to as u32;
        // The same bank, or the memory of the console on both sides.
        let near = self.near(t);
        if near || self.b.plain && t >= 0xC000 && here >= 0xC000 {
            let k = if near { self.bank(t) } else { t };
            if t < 0xC000 { self.out.push(k); }
            if self.step() { self.a.sti(4, At(RBX, KEY), k); let e = self.j.exit; self.a.jmp_to(e); } else { self.j.link(self.a, KEY, k); }
            return;
        }
        // Which bank is there is only known then.
        if t < 0xC000 { self.out.push(t | ELSEWHERE); }
        self.a.ld(4, RAX, At(RBX, BANKS + (to as i32 >> 10) * 4)); self.a.alui(OR, 4, R(RAX), t);
        self.go();
    }
    /// Always there together with this block.
    fn near(&self, t: u32) -> bool { self.key & 0xFFFF < 0xC000 && self.edge.0 <= t && t < self.edge.1 }
    fn bank(&self, t: u32) -> u32 { t | (self.key & 0x1FFF_0000).wrapping_add((t >> 13).wrapping_sub((self.key & 0xFFFF) >> 13) << 16) }
    /// To the address in EAX.
    fn far(&mut self) { self.a.mov(4, RCX, RAX); self.a.sh(SHR, 4, R(RCX), 10); self.a.alu(OR, 4, RAX, Ix(RBX, RCX, 2, BANKS)); self.go(); }
    fn go(&mut self) { if self.step() { self.a.st(4, At(RBX, KEY), RAX); let e = self.j.exit; self.a.jmp_to(e); } else { let i = self.j.indirect; self.a.jmp_to(i); } }
    fn next(&self) -> u16 { self.i.at.wrapping_add(self.i.len as u16) }
    /// Leaves for good, to go on at the next instruction.
    fn leave(&mut self) {
        self.settle();
        let n = self.next() as u32;
        self.a.ld(4, RAX, At(RBX, BANKS + (n as i32 >> 10) * 4)); self.a.alui(OR, 4, R(RAX), n); self.a.st(4, At(RBX, KEY), RAX);
        let e = self.j.exit; self.a.jmp_to(e);
    }

    // ---- Memory ----
    /// HL, or the index register that takes its place.
    fn hl(&self) -> Rm { match self.i.ix { 0 => HL, 1 => At(RBX, offset_of!(Cpu, ix) as i32), _ => At(RBX, offset_of!(Cpu, iy) as i32) } }
    fn r16(&self, r: u8) -> Rm { match r & 3 { 0 => BC, 1 => DE, 2 => self.hl(), _ => SP } }
    /// A register of an instruction that does not touch the memory: H and L may be halves of IX or IY.
    fn half(&self, r: u8) -> Rm { match (r, self.hl()) { (4, At(b, d)) if self.i.ix > 0 => At(b, d + 1), (5, m) if self.i.ix > 0 => m, _ => r8(r) } }
    /// Address of (HL) or (IX + d) in ESI.
    fn place(&mut self) { let r = self.hl(); self.a.ld(2, RSI, r); if self.i.ix > 0 && self.i.d != 0 { self.a.lea(4, RSI, At(RSI, self.i.d as i32)); self.a.ld(2, RSI, R(RSI)); } }
    fn read(&mut self) { self.a.mov(4, RCX, RSI); self.a.sh(SHR, 4, R(RCX), 10); self.a.ld(8, RAX, Ix(R13, RCX, 3, 0)); self.a.ld(1, RAX, Ix(RAX, RSI, 0, 0)); }
    fn stored(&mut self) { let (at, k) = (self.a.here(), self.next() as u32); self.j.may_leave(at, k, self.late as u16, self.count as u16); }
    fn write(&mut self) { let f = self.b.wr8; self.a.call_to(f); self.stored(); }
    /// `w` bytes at an address known now.
    fn read_at(&mut self, w: u8, at: u16) {
        let last = at.wrapping_add(w as u16 - 1);
        if self.b.plain && at >= 0xC000 && last & 0x1FFF >= at & 0x1FFF { return self.a.ld(w, RAX, At(RBP, at as i32 & 0x1FFF)); }
        if at >> 10 == last >> 10 { self.a.ld(8, RAX, At(R13, (at as i32 >> 10) * 8)); return self.a.ld(w, RAX, At(RAX, at as i32)); }
        self.a.movi(RSI, at as u32); let f = self.b.rd16; self.a.call_to(f);
    }
    /// EDI, `w` bytes.
    fn write_at(&mut self, w: u8, at: u16) {
        if self.b.plain && (0xC000..0xFC00 - 1).contains(&at) && at & 0x1FFF != 0x1FFF {
            let p = at as i32 & 0x1FFF;
            self.a.alui(CMP, w, At(RBP, p + MARKS as i32), 0);
            let code = self.a.jcc(NZ);
            self.a.st(w, At(RBP, p), RDI);
            let on = self.a.jmp();
            self.a.land(code);
            self.a.movi(RSI, at as u32); let f = if w == 1 { self.b.wr8 } else { self.b.wr16_leave }; self.a.call_to(f); self.stored();
            self.a.land(on);
            return;
        }
        self.a.movi(RSI, at as u32); let f = if w == 1 { self.b.wr8 } else { self.b.wr16_leave }; self.a.call_to(f); self.stored();
    }
    /// Pushes EDI, and goes on elsewhere.
    fn push(&mut self) { let f = self.b.wr16; self.to_stack(f); }
    /// Pushes EDI: what follows may be what was written.
    fn save(&mut self) { let f = self.b.wr16_leave; self.to_stack(f); self.stored(); }
    fn to_stack(&mut self, f: usize) { self.a.ld(2, RSI, SP); self.a.alui(SUB, 4, R(RSI), 2); self.a.ld(2, RSI, R(RSI)); self.a.st(2, SP, RSI); self.a.call_to(f); }
    fn pop(&mut self) { self.a.ld(2, RSI, SP); let f = self.b.rd16; self.a.call_to(f); self.a.alui(ADD, 2, SP, 2); }

    // ---- Flags: those of the host have the places of the Z80 once in AH ----
    /// After an addition or a subtraction, result in AL. `yx`: where the unofficial flags come from.
    fn arith(&mut self, carry: bool, minus: bool, yx: Rm, number: Option<u8>) {
        let l = self.live;
        if carry && l & FC != 0 { self.a.set(C, CY); }
        let rest = l & !FC;
        if rest & (YX | FP | FN) == 0 {
            if rest != 0 { self.a.lahf(); self.keep_ah(); }
            self.fresh = Some(Fresh { carry, parity: false });
            return;
        }
        self.a.lahf(); self.a.set(O, R(RCX)); self.a.ld(1, RCX, R(RCX));
        self.a.mov(4, RDX, RAX); self.a.sh(SHR, 4, R(RDX), 8); self.a.alui(AND, 4, R(RDX), (FS | FZ | FH) as u32);
        self.a.lea(4, RDX, Ix(RDX, RCX, 2, if minus { FN as i32 } else { 0 }));
        if rest & YX != 0 {
            match number { Some(n) => if n & YX != 0 { self.a.alui(OR, 4, R(RDX), (n & YX) as u32); }, None => { self.a.ld(1, RCX, yx); self.a.alui(AND, 4, R(RCX), YX as u32); self.a.alu(OR, 4, RDX, R(RCX)); } }
        }
        self.a.st(1, F, RDX);
    }
    fn keep_ah(&mut self) { let At(b, d) = F else { return }; self.a.st_ah(b, d); }
    /// After a logical operation or a test of AL; `carry`: it is now zero for the Z80 too.
    fn logic(&mut self, carry: bool, half: bool) {
        let l = self.live;
        if carry && l & FC != 0 { self.a.sti(1, CY, 0); }
        let rest = l & !FC;
        if rest & (YX | FH | FN) == 0 {
            if rest != 0 { self.a.lahf(); self.keep_ah(); }
            self.fresh = Some(Fresh { carry, parity: true });
            return;
        }
        self.a.lahf();
        self.a.mov(4, RCX, RAX); self.a.sh(SHR, 4, R(RCX), 8); self.a.alui(AND, 4, R(RCX), (FS | FZ | FP) as u32);
        if half { self.a.alui(OR, 4, R(RCX), FH as u32); }
        if rest & YX != 0 { self.a.mov(4, RDX, RAX); self.a.alui(AND, 4, R(RDX), YX as u32); self.a.alu(OR, 4, RCX, R(RDX)); }
        self.a.st(1, F, RCX);
    }
    /// Keeps S, Z and P, replaces the rest by `with` and the unofficial flags of `yx`.
    fn low(&mut self, with: u8, yx: Rm) {
        if self.live & (YX | FH | FN) == 0 { return; }
        self.a.ld(1, RCX, F); self.a.alui(AND, 4, R(RCX), (FS | FZ | FP) as u32);
        self.a.ld(1, RDX, yx); self.a.alui(AND, 4, R(RDX), YX as u32); self.a.alu(OR, 4, RCX, R(RDX));
        if with != 0 { self.a.alui(OR, 4, R(RCX), with as u32); }
        self.a.st(1, F, RCX);
    }
    /// The carry of the Z80 goes to the host.
    fn carry(&mut self) { self.a.ld(1, RCX, CY); self.a.un(3, 1, R(RCX)); }
    /// A with an operand, or a number.
    fn alu(&mut self, op: u8, with: Rm, number: Option<u8>) {
        let host = [ADD, ADC, SUB, SBB, AND, XOR, OR, SUB][op as usize];
        self.a.ld(1, RAX, A);
        if matches!(op, 1 | 3) { self.carry(); }
        match number { Some(n) => self.a.alui(host, 1, R(RAX), n as u32), None => self.a.alu(host, 1, RAX, with) }
        if op != 7 { self.a.st(1, A, RAX); }
        if (4..7).contains(&op) { self.logic(true, op == 4); } else if op == 7 { self.arith(true, true, with, number); } else { self.arith(true, op > 1, R(RAX), None); }
    }
    /// Rotations and shifts of AL.
    fn turn(&mut self, k: u8) {
        if matches!(k, 2 | 3) { self.carry(); }
        self.a.sh([ROL, ROR, RCL, RCR, SHL, SAR, SHL, SHR][k as usize], 1, R(RAX), 1);
        if self.live & FC != 0 { self.a.set(C, CY); }
        if k == 6 { self.a.alui(OR, 1, R(RAX), 1); }
    }
    /// The jump taken when condition `c` (NZ, Z, NC, C, PO, PE, P, M) is false.
    fn unless(&mut self, c: u8) -> usize {
        let cc = match (self.fresh, c >> 1) {
            (Some(_), 0) => 4, (Some(Fresh { carry: true, .. }), 1) => 2, (Some(f), 2) => if f.parity { 10 } else { O }, (Some(_), 3) => 8,
            // The host flags are lost.
            (_, 1) => { self.fresh = None; self.a.alui(CMP, 1, CY, 0); 5 }
            (_, k) => { self.a.testi(1, F, [FZ, 0, FP, FS][k as usize] as u32); 5 }
        };
        self.a.jcc(cc ^ (c & 1))
    }

    /// False when nothing follows. `wait`: length of a loop that only waits, or 0.
    fn one(&mut self, wait: u32) -> bool {
        let old = self.fresh.take();
        let (t, more) = time(&self.i);
        self.late += t;
        self.count += self.i.fetch as u32;
        self.fetched += self.i.fetch as u32;
        match self.i.set { 0xCB => { self.bits(); true } 0xED => self.extended(), _ => self.main(old, wait, more) }
    }
    fn main(&mut self, old: Option<Fresh>, wait: u32, more: u32) -> bool {
        let Ins { op, n, .. } = self.i;
        let (x, y) = (op >> 3 & 7, op & 7);
        let hl = self.hl();
        match op {
            0x00 => self.fresh = old,
            0x08 => { let (a, b) = (At(RBX, AF2 - 4), At(RBX, AF2)); self.a.ld(4, RAX, a); self.a.ld(4, RCX, b); self.a.st(4, a, RCX); self.a.st(4, b, RAX); }
            0xD9 => { let (a, b) = (At(RBX, REGS), At(RBX, REGS2)); self.a.ld(8, RAX, a); self.a.ld(8, RCX, b); self.a.st(8, a, RCX); self.a.st(8, b, RAX); }
            0xEB => { self.a.ld(2, RAX, DE); self.a.ld(2, RCX, HL); self.a.st(2, DE, RCX); self.a.st(2, HL, RAX); }
            0xE3 => { self.a.ld(2, RSI, SP); let f = self.b.rd16; self.a.call_to(f); self.a.ld(2, RDI, hl); self.a.st(2, hl, RAX); self.a.ld(2, RSI, SP); let f = self.b.wr16_leave; self.a.call_to(f); self.stored(); }
            0x01 | 0x11 | 0x21 | 0x31 => { let r = self.r16(op >> 4); self.a.sti(2, r, n as u32); self.fresh = old; }
            0x02 | 0x12 => { self.a.ld(2, RSI, if op == 2 { BC } else { DE }); self.a.ld(1, RDI, A); self.write(); }
            0x0A | 0x1A => { self.a.ld(2, RSI, if op == 0x0A { BC } else { DE }); self.read(); self.a.st(1, A, RAX); }
            0x22 => { self.a.ld(2, RDI, hl); self.write_at(2, n); }
            0x2A => { self.read_at(2, n); self.a.st(2, hl, RAX); }
            0x32 => { self.a.ld(1, RDI, A); self.write_at(1, n); }
            0x3A => { self.read_at(1, n); self.a.st(1, A, RAX); }
            0x03 | 0x13 | 0x23 | 0x33 | 0x0B | 0x1B | 0x2B | 0x3B => { let r = self.r16(op >> 4); self.a.alui(if op & 8 == 0 { ADD } else { SUB }, 2, r, 1); }
            0x34 | 0x35 => { self.place(); self.read(); self.a.alui(if y == 4 { ADD } else { SUB }, 1, R(RAX), 1); self.a.mov(4, RDI, RAX); self.arith(false, y == 5, R(RAX), None); self.write(); self.fresh = None; }
            _ if op < 0x40 && matches!(y, 4 | 5) => { let r = self.half(x); self.a.ld(1, RAX, r); self.a.alui(if y == 4 { ADD } else { SUB }, 1, R(RAX), 1); self.a.st(1, r, RAX); self.arith(false, y == 5, R(RAX), None); }
            0x36 => { self.place(); self.a.movi(RDI, n as u32); self.write(); }
            _ if op < 0x40 && y == 6 => { let r = self.half(x); self.a.sti(1, r, n as u32); self.fresh = old; }
            0x07 | 0x0F | 0x17 | 0x1F => { self.a.ld(1, RAX, A); self.turn(x); self.a.st(1, A, RAX); self.low(0, R(RAX)); }
            0x09 | 0x19 | 0x29 | 0x39 => {
                let r = self.r16(op >> 4);
                self.a.ld(2, RAX, hl); self.a.ld(2, RDX, r);
                self.a.mov(4, RDI, RAX); self.a.alu(XOR, 4, RDI, R(RDX));
                self.a.alu(ADD, 2, RAX, R(RDX)); self.a.st(2, hl, RAX);
                if self.live & FC != 0 { self.a.set(C, CY); }
                if self.live & (YX | FH | FN) != 0 {
                    self.a.alu(XOR, 4, RDI, R(RAX)); self.a.sh(SHR, 4, R(RDI), 8); self.a.alui(AND, 4, R(RDI), FH as u32);
                    self.a.sh(SHR, 4, R(RAX), 8);
                    self.low(0, R(RAX));
                    self.a.alu(OR, 1, RDI, F); self.a.st(1, F, RDI);
                }
            }
            0x10 => {
                self.a.alui(SUB, 1, r8(0), 1);
                let skip = self.a.jcc(Z);
                let kept = (self.late, self.count);
                self.late += more;
                self.jump(0);
                (self.late, self.count) = kept;
                self.a.land(skip);
            }
            0x18 | 0xC3 => return self.jump(wait),
            0x20 | 0x28 | 0x30 | 0x38 => { self.fresh = old; self.when(x & 3, more, |t| { t.jump(wait); }); }
            _ if op >= 0xC0 && y == 2 => { self.fresh = old; self.when(x, 0, |t| { t.jump(wait); }); }
            _ if op >= 0xC0 && y == 4 => { self.fresh = old; self.when(x, more, |t| t.call()); }
            _ if op >= 0xC0 && y == 0 => { self.fresh = old; self.when(x, more, |t| { t.pop(); t.settle(); t.far(); }); }
            0xCD => { self.call(); return false; }
            0xC9 => { self.pop(); self.settle(); self.far(); return false; }
            0xC7 | 0xCF | 0xD7 | 0xDF | 0xE7 | 0xEF | 0xF7 | 0xFF => { let back = self.next(); self.a.movi(RDI, back as u32); self.push(); self.follow(back); self.link(op as u16 & 0x38); return false; }
            0x27 => { self.a.mov(8, RCX, RBX); self.a.call_far(daa as usize); }
            0x2F => { self.a.ld(1, RAX, A); self.a.un(2, 1, R(RAX)); self.a.st(1, A, RAX); self.low(FH | FN, R(RAX)); }
            0x37 => { self.a.sti(1, CY, 1); self.low(0, A); }
            0x3F => {
                self.a.ld(1, RAX, CY); self.a.mov(4, RDI, RAX); self.a.alui(XOR, 4, R(RAX), 1); self.a.st(1, CY, RAX);
                self.low(0, A);
                if self.live & FH != 0 { self.a.sh(SHL, 4, R(RDI), 4); self.a.alu(OR, 1, RDI, F); self.a.st(1, F, RDI); }
            }
            0x76 => { self.settle(); self.a.sti(1, HALT, 1); self.a.sti(8, At(RBX, NEXT), 0); self.leave(); return false; }
            0x40..=0x7F => match (x, y) {
                (6, _) => { self.place(); self.a.ld(1, RDI, r8(y)); self.write(); }
                (_, 6) => { self.place(); self.read(); self.a.st(1, r8(x), RAX); }
                _ => { if x != y { let (to, from) = (self.half(x), self.half(y)); self.a.ld(1, RAX, from); self.a.st(1, to, RAX); } self.fresh = old; }
            },
            0x80..=0xBF => { let with = if y == 6 { self.place(); self.read(); self.a.mov(4, RDI, RAX); R(RDI) } else { self.half(y) }; self.alu(x, with, None); }
            _ if y == 6 => self.alu(x, R(RAX), Some(n as u8)),
            0xC1 | 0xD1 | 0xE1 => { self.pop(); let r = self.r16(x >> 1); self.a.st(2, r, RAX); }
            0xF1 => { self.pop(); self.a.st(1, F, RAX); self.a.mov(4, RDX, RAX); self.a.sh(SHR, 4, R(RDX), 8); self.a.st(1, A, RDX); self.a.alui(AND, 4, R(RAX), 1); self.a.st(1, CY, RAX); }
            0xC5 | 0xD5 | 0xE5 => { let r = self.r16(x >> 1); self.a.ld(2, RDI, r); self.save(); }
            0xF5 => { self.a.ld(1, RDI, A); self.a.sh(SHL, 4, R(RDI), 8); self.a.ld(1, RAX, F); self.a.alui(AND, 4, R(RAX), 0xFE); self.a.alu(OR, 4, RDI, R(RAX)); self.a.ld(1, RAX, CY); self.a.alu(OR, 4, RDI, R(RAX)); self.save(); }
            0xD3 => { self.a.movi(RSI, n as u32); self.a.ld(1, RDI, A); self.put(); }
            0xDB => { self.settle(); self.a.movi(RSI, n as u32); let f = self.b.input; self.a.call_to(f); self.a.st(1, A, RAX); }
            0xE9 => { self.settle(); self.a.ld(2, RAX, hl); self.far(); return false; }
            0xF9 => { self.a.ld(2, RAX, hl); self.a.st(2, SP, RAX); self.fresh = old; }
            0xF3 => { self.a.sti(1, IME, 0); self.a.sti(1, IFF2, 0); self.fresh = old; }
            0xFB => { self.a.alui(CMP, 1, IME, 1); let on = self.a.jcc(Z); self.a.sti(1, IME, 2); self.a.land(on); self.a.sti(1, IFF2, 1); self.settle(); self.a.sti(8, At(RBX, NEXT), 0); self.leave(); return false; }
            _ => {}
        }
        true
    }
    /// EDI to the port in ESI.
    fn put(&mut self) { self.settle(); let f = self.b.output; self.a.call_to(f); self.stored(); }
    /// What only runs if condition `c` holds, and never comes back.
    fn when(&mut self, c: u8, more: u32, f: impl FnOnce(&mut Self)) {
        let skip = self.unless(c);
        let kept = (self.late, self.count, self.fresh.take());
        self.late += more;
        f(self);
        (self.late, self.count, self.fresh) = kept;
        self.a.land(skip);
    }
    /// The code that a call comes back to is translated too.
    fn follow(&mut self, back: u16) { let t = back as u32; if t < 0xC000 { let k = if self.near(t) { self.bank(t) } else { t | ELSEWHERE }; self.out.push(k); } }
    fn call(&mut self) { let (back, to) = (self.next(), self.i.n); self.a.movi(RDI, back as u32); self.push(); self.follow(back); self.link(to); }
    fn jump(&mut self, wait: u32) -> bool {
        let to = if self.i.op >= 0xC0 { self.i.n } else { self.next().wrapping_add(self.i.n as u8 as i8 as u16) };
        let count = self.fetched;
        self.settle();
        if wait > 0 { self.a.st(8, At(RBX, CYC), R12); self.a.mov(8, RCX, RBP); self.a.movi(RDX, wait); self.a.movi(R8, count); self.a.call_far(idle as usize); self.a.ld(8, R12, At(RBX, CYC)); }
        self.link(to);
        false
    }
    /// The set CB: rotations, then tests, clears and sets of a bit.
    fn bits(&mut self) {
        let Ins { op, ix, .. } = self.i;
        let (k, r) = (op >> 3 & 7, op & 7);
        let mem = r == 6 || ix > 0;
        if op >= 0x80 && !mem { if op < 0xC0 { self.a.alui(AND, 1, r8(r), !(1u32 << k) & 255); } else { self.a.alui(OR, 1, r8(r), 1 << k); } return; }
        if mem { self.place(); self.read(); } else { self.a.ld(1, RAX, r8(r)); }
        match op >> 6 {
            0 => { self.turn(k); self.a.mov(4, RDI, RAX); self.a.test(1, RAX, RAX); self.logic(false, false); }
            1 => {
                let l = self.live & !FC;
                if l & YX != 0 { self.a.mov(4, RDI, if mem { RSI } else { RAX }); if mem { self.a.sh(SHR, 4, R(RDI), 8); } }
                self.a.alui(AND, 1, R(RAX), 1 << k);
                if l & (YX | FH | FN) == 0 { return self.logic(false, true); }
                self.live &= !YX;
                self.logic(false, true);
                if l & YX != 0 { self.a.alui(AND, 4, R(RDI), YX as u32); self.a.alu(OR, 1, RDI, F); self.a.st(1, F, RDI); }
                return;
            }
            2 => { self.a.alui(AND, 1, R(RAX), !(1u32 << k) & 255); self.a.mov(4, RDI, RAX); }
            _ => { self.a.alui(OR, 1, R(RAX), 1 << k); self.a.mov(4, RDI, RAX); }
        }
        if mem { if r != 6 { self.a.st(1, r8(r), RDI); } self.write(); self.fresh = None; } else { self.a.st(1, r8(r), RDI); }
    }
    /// The set ED.
    fn extended(&mut self) -> bool {
        let Ins { op, n, .. } = self.i;
        let (x, y) = (op >> 3 & 7, op & 7);
        match op {
            0x40..=0x7F => match y {
                0 => { self.settle(); self.a.ld(1, RSI, r8(1)); let f = self.b.input; self.a.call_to(f); if x != 6 { self.a.st(1, r8(x), RAX); } self.a.test(1, RAX, RAX); self.logic(false, false); }
                1 => { self.a.ld(1, RSI, r8(1)); if x == 6 { self.a.movi(RDI, 0); } else { self.a.ld(1, RDI, r8(x)); } self.put(); }
                2 => {
                    let (minus, r) = (op & 8 == 0, self.r16(op >> 4));
                    self.a.ld(2, RAX, HL); self.a.ld(2, RDX, r);
                    self.a.mov(4, RDI, RAX); self.a.alu(XOR, 4, RDI, R(RDX));
                    self.carry();
                    self.a.alu(if minus { SBB } else { ADC }, 2, RAX, R(RDX));
                    self.a.st(2, HL, RAX);
                    if self.live & FC != 0 { self.a.set(C, CY); }
                    if self.live & !FC == 0 { return true; }
                    self.a.set(O, R(RCX)); self.a.lahf(); self.a.ld(1, RCX, R(RCX));
                    self.a.sh(SHR, 4, R(RAX), 8); self.a.alui(AND, 4, R(RAX), (FS | FZ) as u32);
                    self.a.lea(4, RAX, Ix(RAX, RCX, 2, if minus { FN as i32 } else { 0 }));
                    self.a.ld(2, RDX, HL); self.a.alu(XOR, 4, RDI, R(RDX));
                    for (r, m) in [(RDI, FH), (RDX, YX)] { self.a.sh(SHR, 4, R(r), 8); self.a.alui(AND, 4, R(r), m as u32); self.a.alu(OR, 4, RAX, R(r)); }
                    self.a.st(1, F, RAX);
                }
                3 => { let r = self.r16(op >> 4); if op & 8 == 0 { self.a.ld(2, RDI, r); self.write_at(2, n); } else { self.read_at(2, n); self.a.st(2, r, RAX); } }
                4 => { self.a.movi(RAX, 0); self.a.alu(SUB, 1, RAX, A); self.a.st(1, A, RAX); self.arith(true, true, R(RAX), None); }
                5 => { self.a.ld(1, RAX, IFF2); self.a.st(1, IME, RAX); self.pop(); self.settle(); self.a.sti(8, At(RBX, NEXT), 0); self.far(); return false; }
                6 => self.a.sti(1, IM, match op & 0x18 { 0x10 => 1, 0x18 => 2, _ => 0 }),
                _ => match op {
                    0x47 => { self.a.ld(1, RAX, A); self.a.st(1, IR, RAX); }
                    // R is the count of fetches: it is moved so that it reads right.
                    0x4F => { self.settle(); self.a.ld(1, RAX, A); self.a.st(1, R7, RAX); self.a.st(4, At(RBX, COUNT), RAX); }
                    0x57 | 0x5F => {
                        if op == 0x57 { self.a.ld(1, RAX, IR); } else { self.settle(); self.a.ld(4, RAX, At(RBX, COUNT)); self.a.alui(AND, 4, R(RAX), 0x7F); self.a.ld(1, RCX, R7); self.a.alui(AND, 4, R(RCX), 0x80); self.a.alu(OR, 4, RAX, R(RCX)); }
                        self.a.st(1, A, RAX);
                        if self.live & !FC != 0 {
                            self.a.ld(1, RCX, IFF2); self.a.sh(SHL, 4, R(RCX), 2);
                            self.a.mov(4, RDX, RAX); self.a.alui(AND, 4, R(RDX), (FS | YX) as u32); self.a.alu(OR, 4, RCX, R(RDX));
                            self.a.movi(RDX, 0); self.a.test(1, RAX, RAX); self.a.set(Z, R(RDX)); self.a.sh(SHL, 4, R(RDX), 6); self.a.alu(OR, 4, RCX, R(RDX));
                            self.a.st(1, F, RCX);
                        }
                    }
                    0x67 | 0x6F => {
                        self.place(); self.read();
                        self.a.ld(1, RDX, A); self.a.mov(4, RCX, RDX); self.a.alui(AND, 4, R(RDX), 15);
                        self.a.mov(4, RDI, RAX);
                        if op == 0x6F { self.a.sh(SHL, 4, R(RDI), 4); self.a.alu(OR, 4, RDI, R(RDX)); self.a.sh(SHR, 4, R(RAX), 4); }
                        else { self.a.sh(SHR, 4, R(RDI), 4); self.a.sh(SHL, 4, R(RDX), 4); self.a.alu(OR, 4, RDI, R(RDX)); self.a.alui(AND, 4, R(RAX), 15); }
                        self.a.ld(1, RDI, R(RDI));
                        self.a.alui(AND, 4, R(RCX), 0xF0); self.a.alu(OR, 4, RAX, R(RCX)); self.a.st(1, A, RAX);
                        self.a.test(1, RAX, RAX); self.logic(false, false);
                        self.write();
                        self.fresh = None;
                    }
                    _ => {}
                },
            },
            _ if moves(op) => {
                self.settle();
                // OUTI: what fills the video memory fastest, when only the counter matters.
                if op == 0xA3 && self.live & !(FZ | FN) == 0 {
                    self.a.ld(2, RSI, HL); self.read(); self.a.mov(4, RDI, RAX);
                    self.a.alui(ADD, 2, HL, 1);
                    self.a.ld(1, RAX, r8(0)); self.a.alui(SUB, 1, R(RAX), 1); self.a.st(1, r8(0), RAX);
                    if self.live & FZ != 0 { self.a.lahf(); self.keep_ah(); }
                    if self.live & FN != 0 { self.a.ld(1, RCX, F); self.a.alui(AND, 4, R(RCX), !FN as u32 & 0xFF); self.a.mov(4, RDX, RDI); self.a.sh(SHR, 4, R(RDX), 6); self.a.alui(AND, 4, R(RDX), FN as u32); self.a.alu(OR, 4, RCX, R(RDX)); self.a.st(1, F, RCX); }
                    self.a.ld(1, RSI, r8(1));
                    self.put();
                    return true;
                }
                // LDI, LDD without their flags.
                if matches!(op, 0xA0 | 0xA8) && self.live & (YX | FH | FN) == 0 {
                    let by = if op == 0xA0 { ADD } else { SUB };
                    self.a.ld(2, RSI, HL); self.read(); self.a.mov(4, RDI, RAX);
                    self.a.ld(2, RSI, DE);
                    self.a.alui(by, 2, HL, 1); self.a.alui(by, 2, DE, 1);
                    self.a.alui(SUB, 2, BC, 1);
                    if self.live & FP != 0 { self.a.set(NZ, R(RAX)); self.a.ld(1, RAX, R(RAX)); self.a.ld(1, RCX, F); self.a.alui(AND, 4, R(RCX), (FS | FZ) as u32); self.a.lea(4, RCX, Ix(RCX, RAX, 2, 0)); self.a.st(1, F, RCX); }
                    self.write();
                    return true;
                }
                let at = self.i.at as u32 | self.key & STEP;
                self.a.st(8, At(RBX, CYC), R12); self.a.mov(8, RCX, RBP); self.a.movi(RDX, op as u32); self.a.movi(R8, at); self.a.call_far(block as usize); self.a.ld(8, R12, At(RBX, CYC));
                if op & 0x10 == 0 {
                    // It may have changed the banks, or this very code.
                    self.a.alui(CMP, 8, At(RBX, NEXT), 0);
                    let on = self.a.jcc(NZ);
                    self.leave();
                    self.a.land(on);
                    return true;
                }
                self.far();
                return false;
            }
            _ => {}
        }
        true
    }
}
