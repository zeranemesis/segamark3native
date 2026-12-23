//! The Master System around its processor: memory map, cartridges, sockets, interrupts, and the clock that drives everything.
//! The clock counts those of the processor: 228 for each line of the picture.
use crate::lang::tr;
use crate::{asm::Asm, carts::{crc, Chip, Kind, Plug}, cheats::Poke, jit::{Jit, MARKS}, psg::{self, Level, Psg}, vdp, z80::{self, Bus, Cpu, Map, ELSEWHERE, STEP}};
use std::alloc::{alloc_zeroed, dealloc, handle_alloc_error, Layout};

// Places in `mem`.
const RAM: usize = 0;
/// 32K that a cartridge may have.
const KEPT: usize = 0x2000;
const ROOM: usize = 0x8000;
pub const VRAM: usize = 0xA000;
pub const W: usize = 256;
pub const H: usize = 240;
const LINE: u64 = 228;
/// Pages of 8K: numbers of those of the memory of the cartridge.
const CART: u32 = 0x1000;

// Buttons: pads one after the other, then the pause of the console.
pub const PAUSE: u32 = 1 << 12;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Io {
    pub frame: u64, line_at: u64,
    /// Time given to the processor alone, which nobody hears nor sees.
    hidden: u64,
    pub line: u32, pub tall: u32,
    pub v: [u8; 16], cram: [u8; 32],
    addr: u32, what: u32, half: u32, ahead: u32, hint: u32, count: u32,
    pub status: u8, pub scroll: u8, latched: u8, eye: u8,
    /// Ports 3E and 3F; where the latch of the sound of the FM chip stands.
    memory: u8, pub sockets: u8, mix: u8, turn: u8,
    /// Registers of the cartridge, then the page in each 8K.
    m: [u32; 4], control: u32, slot: [u32; 6], high: u32,
    pressed: u32, stick: [u32; 2], ball: [i32; 2], spin: u64,
}

#[repr(C)]
pub struct Sms {
    /// Everything the processor can write and run, then the memory of the picture.
    pub mem: [u8; MARKS],
    /// Must follow `mem`: where code was translated from.
    pub marks: [u8; MARKS],
    pub cpu: Cpu, pub io: Io, pub psg: Psg,
    // Below: nothing that a saved state holds.
    pub map: Map,
    pub rom: Vec<u8>, pages: u32, /** Tells games apart. */ pub sum: u32, pub kind: Kind, pub japan: bool,
    pub jit: Jit, bus: Bus, pub pcm: Vec<[i16; 2]>, level: Level,
    pub dots: Vec<u32>, pub inks: [u32; 32], pub skip: bool,
    /// The last picture of each eye, and what is shown of them.
    eyes: [Vec<u32>; 2], shown: Vec<u32>,
    /// Buttons down, the place aimed at in dots, how far the hand moved.
    pub keys: u32, pub aim: [i32; 2], pub moved: [i32; 2],
    /// Choices of the player.
    pub all: bool, pub fm: bool, pub pal: bool, pub crop: bool, pub glasses: u8, /** Lines more for the processor. */ pub boost: u32,
    odd: bool, fresh: bool,
    /// Cheat codes; and each 1K of the addresses of the game that they change, as the processor sees it.
    pokes: Vec<Poke>, masks: Vec<(usize, Box<[u8; 0x400]>)>,
    /// One instruction at a time, always: slower, to check the blocks against.
    pub step: bool,
    pub early: usize,
}
const SCALE: [(u8, u8); H] = [(1, 1); H];

/// A machine in memory that never moves: the native code holds its addresses.
pub struct Console(*mut Sms);
unsafe impl Send for Console {}
impl std::ops::Deref for Console { type Target = Sms; fn deref(&self) -> &Sms { unsafe { &*self.0 } } }
impl std::ops::DerefMut for Console { fn deref_mut(&mut self) -> &mut Sms { unsafe { &mut *self.0 } } }
impl Drop for Console { fn drop(&mut self) { unsafe { std::ptr::drop_in_place(self.0); dealloc(self.0 as *mut u8, Layout::new::<Sms>()); } } }

impl Console {
    /// `kind`: from the game before any patch.
    pub fn new(mut rom: Vec<u8>, kind: Kind) -> Result<Console, String> {
        if rom.is_empty() { return Err(tr("FICHIER VIDE", "EMPTY FILE").into()); }
        // Some copiers put 512 bytes before the game.
        if rom.len() % 0x4000 == 512 { rom.drain(..512); }
        rom.truncate(8 << 20);
        let sum = crc(&rom);
        // Whole banks, one that answers nothing, and for one chip, all of them seen in a mirror.
        rom.resize(rom.len().next_multiple_of(if rom.len() < 0x4000 { 0x2000 } else { 0x4000 }), 0xFF);
        let pages = rom.len() as u32 >> 13;
        if kind.chip == Chip::Janggun { let n = rom.len(); rom.extend_from_within(..); for b in &mut rom[n..] { *b = b.reverse_bits(); } }
        rom.resize(rom.len() + 0x2000, 0xFF);
        unsafe {
            let layout = Layout::new::<Sms>();
            let p = alloc_zeroed(layout) as *mut Sms;
            if p.is_null() { handle_alloc_error(layout); }
            let mut jit = Jit::new(&raw mut (*p).cpu as usize, p as usize, &raw mut (*p).map as usize, z80::KEY_AT, z80::CYC_AT, 1);
            let bus = Bus::new(&mut jit);
            (&raw mut (*p).jit).write(jit);
            (&raw mut (*p).bus).write(bus);
            (&raw mut (*p).rom).write(rom);
            (&raw mut (*p).kind).write(kind);
            (&raw mut (*p).sum).write(sum);
            (&raw mut (*p).pages).write(pages);
            (&raw mut (*p).japan).write(kind.japan);
            (&raw mut (*p).pal).write(kind.pal);
            (&raw mut (*p).pcm).write(Vec::with_capacity(psg::ROOM));
            (&raw mut (*p).level).write(Level::default());
            (&raw mut (*p).dots).write(vec![0; W * H]);
            (&raw mut (*p).shown).write(vec![0; W * H]);
            (&raw mut (*p).eyes).write([vec![0; W * H], vec![0; W * H]]);
            (&raw mut (*p).pokes).write(vec![]);
            (&raw mut (*p).masks).write(vec![]);
            let mut c = Console(p);
            (c.aim, c.all, c.fm) = ([-1; 2], true, true);
            c.reset();
            Ok(c)
        }
    }
    /// Runs to the next vertical blank.
    pub fn frame(&mut self) {
        self.pcm.clear();
        let new = self.keys & !self.io.pressed;
        self.io.pressed = self.keys;
        if new & PAUSE != 0 { self.interrupt(0x66, 11); }
        self.hands();
        self.hold();
        let f = self.io.frame;
        let mut out = vec![];
        while self.io.frame == f { unsafe { run(self.0, &mut out); } }
        self.sound();
        self.see();
    }
}

impl Sms {
    /// The console is turned off and on. What the cartridge keeps stays.
    pub fn reset(&mut self) {
        // What the memory holds before anything is written: some Korean games run it.
        self.mem[..KEPT].fill(if self.kind.japan { 0xF0 } else { 0 });
        self.mem[VRAM..].fill(0);
        self.cpu = unsafe { std::mem::zeroed() };
        self.cpu.sp = 0xDFEE;
        self.io = unsafe { std::mem::zeroed() };
        (self.io.tall, self.io.sockets, self.io.stick) = (192, 0xFF, [128; 2]);
        self.io.m = match self.kind.chip { Chip::Sega => [0, 0, 1, 2], Chip::Zemina4x8 => [3, 2, 1, 0], Chip::Zemina => [0, 0, 1, 1], Chip::Janggun | Chip::Msx | Chip::Nemesis | Chip::Multi8 | Chip::Multi4x8 => [0; 4], _ => [0, 0, 1, 0] };
        // What the program of the console leaves there.
        if !self.kind.bios { self.mem[RAM] = 0xAB; self.cpu.im = 1; }
        // Consoles of Asia start the game at once; elsewhere, this is what their own program (v1.3) leaves.
        if !self.kind.bios && !self.kind.japan { self.io.v[..11].copy_from_slice(&[0x36, 0xE0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFB, 0, 0, 0, 0xFF]); }
        self.psg = Psg::new();
        self.dots.fill(0);
        self.remap();
        self.cpu.key = self.cpu.banks[0];
        self.fresh = false;
        self.jit.flush();
        self.marks.fill(0);
        self.explore();
    }

    // ---- Cheat codes ----
    /// Between two pictures.
    pub fn cheat(&mut self, pokes: Vec<Poke>) {
        let mut blocks: Vec<usize> = pokes.iter().filter(|p| p.at < 0xC000).map(|p| p.at as usize >> 10).collect();
        blocks.sort();
        blocks.dedup();
        self.pokes = pokes;
        self.masks = blocks.into_iter().map(|b| (b, Box::new([0; 0x400]))).collect();
        self.restored();
        // Numbers of the game are inside the native code.
        self.fresh = true;
    }
    /// The memory that codes keep at a value, written again for each picture.
    fn hold(&mut self) {
        for k in 0..self.pokes.len() {
            let (p, page) = (self.pokes[k], self.map.wr[self.pokes[k].at as usize >> 10]);
            let at = if p.at >= 0xC000 { RAM + (p.at as usize & 0x1FFF) } else if page != 0 { page.wrapping_add(p.at as usize) - self.mem.as_ptr() as usize } else { continue };
            let v = p.over(self.mem[at]);
            if v != self.mem[at] { self.store(at, v); }
        }
    }
    /// The 8K number `k` was just placed: what codes change in it is seen in a copy.
    fn mask(&mut self, k: usize) {
        for (b, copy) in self.masks.iter_mut().filter(|m| m.0 >> 3 == k) {
            if self.map.wr[*b] != 0 { continue; }
            copy.copy_from_slice(unsafe { std::slice::from_raw_parts(self.map.rd[*b].wrapping_add(*b * 0x400) as *const u8, 0x400) });
            for p in self.pokes.iter().filter(|p| p.at as usize >> 10 == *b) { let v = &mut copy[p.at as usize & 0x3FF]; *v = p.over(*v); }
            self.map.rd[*b] = (copy.as_ptr() as usize).wrapping_sub(*b * 0x400);
        }
    }

    // ---- Memory map ----
    /// Everything again, after a reset or a saved state.
    fn remap(&mut self) {
        let host = self.mem.as_ptr() as usize;
        self.io.slot = [u32::MAX; 6];
        self.high_map();
        for p in 48..64 { if self.bus.plain { let h = host + RAM + (p & 7) * 0x400 - p * 0x400; (self.map.rd[p], self.map.wr[p]) = (h, h); self.cpu.banks[p] = 0; } }
        // The last addresses are those of the chip of the cartridge, and of the glasses.
        self.map.wr[63] = 0;
        self.banks();
        for k in 0..32 { self.inks[k] = vdp::color(self.io.cram[k]); }
    }
    /// The memory of the cartridge may take the place of the one of the console.
    fn high_map(&mut self) {
        let plain = self.io.high == 0;
        if self.bus.plain != plain { self.fresh = true; self.cpu.next = 0; }
        self.bus.plain = plain;
        let host = self.mem.as_ptr() as usize;
        for p in 48..64usize {
            let (at, bank) = if plain { (RAM + (p & 7) * 0x400, 0) } else { (KEPT + (p - 48) * 0x400, (CART | (p as u32 - 48) >> 3) << 16) };
            let h = host + at - p * 0x400;
            (self.map.rd[p], self.map.wr[p], self.cpu.banks[p]) = (h, if p == 63 { 0 } else { h }, bank);
        }
    }
    /// Page of 8K `page` of the game, or `CART` and one of its memory, goes to the 8K number `k`.
    fn place(&mut self, k: usize, page: u32) {
        if self.io.slot[k] == page { return; }
        self.io.slot[k] = page;
        let to = k * 0x2000;
        let (rd, wr) = if page >= CART { let h = (self.mem.as_ptr() as usize + KEPT + (page as usize & 3) * 0x2000).wrapping_sub(to); (h, h) } else { ((self.rom.as_ptr() as usize + page as usize * 0x2000).wrapping_sub(to), 0) };
        self.map.rd[k * 8..k * 8 + 8].fill(rd);
        self.map.wr[k * 8..k * 8 + 8].fill(wr);
        self.cpu.banks[k * 8..k * 8 + 8].fill(page << 16);
        // The vectors of interrupts never leave.
        if k == 0 && self.kind.chip == Chip::Sega { self.map.rd[0] = self.rom.as_ptr() as usize; self.cpu.banks[0] = 0; }
        self.mask(k);
        // The code that asked may be gone.
        if (self.cpu.key & 0xFFFF) as usize >> 13 == k { self.cpu.next = 0; }
    }
    /// The page that answers nothing.
    fn nothing(&self) -> u32 { (self.rom.len() as u32 >> 13) - 1 }
    fn place8(&mut self, k: usize, page: u32) { let n = self.pages; self.place(k, page % n); }
    /// The same for 16K and 32K.
    fn place16(&mut self, k: usize, bank: u32) { for h in 0..2 { self.place8(k * 2 + h as usize, bank * 2 + h); } }
    /// The banks as the registers of the cartridge ask.
    fn banks(&mut self) {
        let m = self.io.m;
        if self.kind.bios && self.io.memory & 8 != 0 { let n = self.nothing(); for k in 0..6 { self.place(k, n); } return; }
        match self.kind.chip {
            Chip::None => {
                let n = self.pages;
                for k in 0..6 { let p = if k < n { k } else if k < 4 { k % n } else { self.nothing() }; self.place(k as usize, p); }
            }
            Chip::Sega => {
                let shift = match self.io.control & 3 { 0 => 0, s => (4 - s) * 8 };
                self.place16(0, m[1] + shift);
                self.place16(1, m[2] + shift);
                if self.io.control & 8 != 0 { let p = CART | self.io.control >> 1 & 2; self.place(4, p); self.place(5, p | 1); } else { self.place16(2, m[3] + shift); }
            }
            Chip::Codemasters => {
                self.place16(0, m[1]);
                self.place16(1, m[2] & 0x7F);
                self.place8(4, m[3] * 2);
                if m[2] & 0x80 != 0 { self.place(5, CART); } else { self.place8(5, m[3] * 2 + 1); }
            }
            Chip::Korea16 | Chip::Korea16b | Chip::Multi16 | Chip::Zemina | Chip::Hwasung | Chip::Mega | Chip::MegaB => for k in 0..3 { self.place16(k, m[k + 1]); },
            Chip::Janggun => {
                self.place16(0, 0);
                let n = self.pages;
                // Seen in a mirror: the second half of `rom`.
                for (k, r, by) in [(2, 2, 2), (3, 3, 2), (4, 0, 0), (5, 1, 0)] { self.place(k, m[r] % n + if m[by] & 0x80 != 0 { n } else { 0 }); }
            }
            Chip::Msx | Chip::Nemesis | Chip::Multi8 => {
                if self.kind.chip == Chip::Nemesis { let n = self.pages; self.place8(0, n - 1); } else { self.place8(0, 0); }
                self.place8(1, if self.kind.chip == Chip::Multi8 { m[1] } else { 1 });
                for (k, r) in [(2, 2), (3, 3), (4, 0), (5, 1)] { self.place8(k, m[r]); }
            }
            Chip::Multi4x8 => { self.place16(0, 0); for (k, r) in [(2, 2), (3, 3), (4, 0), (5, 1)] { self.place8(k, m[r]); } }
            Chip::Zemina4x8 => {
                for (k, r) in [(0, 0), (1, 1)] { self.place8(k, if m[r] & 0x80 != 0 { m[r] } else { 0x3C }); }
                for (k, r) in [(2, 2), (3, 3), (4, 0), (5, 1)] { self.place8(k, m[r]); }
            }
            Chip::Multi2x16 | Chip::Multi2x16b => {
                self.place16(0, m[1]);
                self.place16(1, m[2]);
                // The second bank again, its halves the other way round.
                if m[0] == if self.kind.chip == Chip::Multi2x16 { 1 } else { 3 } { self.place8(4, m[2] * 2 + 1); self.place8(5, m[2] * 2); } else { let n = self.nothing(); self.place(4, n); self.place(5, n); }
            }
            Chip::Multi32 | Chip::Hicom => { let p = m[0]; self.place16(0, p * 2); self.place16(1, p * 2 + 1); self.place16(2, p * 2); }
            Chip::Multi32x16 => {
                let (low, high, menu) = (m[0] * 2, m[0] * 2 + 1, 0x40);
                let last = 0xFF;
                match m[1] & 15 {
                    k @ 0..=3 => { let (a, b) = match k { 0 => (low, low), 1 => (high, high), _ => (low, high) }; self.place16(0, a); self.place16(1, b); self.place8(4, last); self.place8(5, last); }
                    k @ 4..=11 => {
                        self.place16(0, menu);
                        match k {
                            4 | 5 => { self.place16(1, low + k - 4); self.place8(4, last); self.place8(5, last); }
                            6 | 7 => { self.place16(1, 0x7F); self.place16(2, low + k - 6); }
                            8 | 9 => { let b = low + k - 8; self.place16(1, b); self.place8(4, b * 2 + 1); self.place8(5, b * 2); }
                            10 => { self.place16(1, low); self.place16(2, high); }
                            _ => { self.place16(1, high); self.place16(2, low); }
                        }
                    }
                    _ => for k in 0..6 { self.place8(k, last); },
                }
            }
        }
    }
    /// First and last address of what is always there together with `at`.
    fn edge(&self, at: u16) -> Option<(u16, u16)> {
        if at >= 0xC000 || self.map.wr[at as usize >> 10] != 0 { return None; }
        let part = |size: u16| (at & !(size - 1), at | (size - 1));
        Some(match self.kind.chip {
            Chip::None if !self.kind.bios && at < (self.pages.min(6) * 0x2000) as u16 => (0, (self.pages.min(6) * 0x2000 - 1) as u16),
            Chip::Sega if at < 0x400 => (0, 0x3FF),
            Chip::Sega if at < 0x4000 => (0x400, 0x3FFF),
            Chip::Sega | Chip::Korea16 | Chip::Korea16b | Chip::Multi16 | Chip::Zemina | Chip::Hwasung | Chip::Mega | Chip::MegaB | Chip::Multi32 | Chip::Hicom => part(0x4000),
            _ => part(0x2000),
        })
    }
    pub fn peek(&self, at: u16) -> u8 { unsafe { *(self.map.rd[at as usize >> 10].wrapping_add(at as usize) as *const u8) } }
    pub fn write(&mut self, at: u16, v: u8) {
        let page = self.map.wr[at as usize >> 10];
        if page != 0 { return self.store(page.wrapping_add(at as usize) - self.mem.as_ptr() as usize, v); }
        if at >= 0xC000 { let host = self.map.rd[63].wrapping_add(at as usize) - self.mem.as_ptr() as usize; self.store(host, v); }
        self.ask(at, v as u32);
    }
    fn store(&mut self, at: usize, v: u8) { self.mem[at] = v; if self.marks[at] != 0 { self.rewritten(at); } }
    pub fn rewritten(&mut self, at: usize) {
        if self.marks[at] != 0 && self.jit.changed(at as u32) { self.cpu.next = 0; }
        self.marks[at] = 0;
    }
    /// A write that only the cartridge sees.
    fn ask(&mut self, at: u16, v: u32) {
        if (0xFFF8..0xFFFC).contains(&at) { self.io.eye = v as u8 & 1; }
        let m = &mut self.io.m;
        match self.kind.chip {
            Chip::None => return,
            Chip::Sega => match at {
                0xFFFC => {
                    self.io.control = v;
                    let high = v >> 4 & 1;
                    if self.io.high != high { self.io.high = high; self.high_map(); }
                }
                0xFFFD.. => m[at as usize & 3] = v,
                _ => return,
            },
            Chip::Codemasters => match at { 0 => m[1] = v, 0x4000 => m[2] = v, 0x8000 => m[3] = v, _ => return },
            Chip::Korea16 => if at == 0xA000 { m[3] = v } else { return },
            Chip::Korea16b => match at { 0x4000 => m[2] = v, 0x8000 => m[3] = v, 0xFFFD.. => m[at as usize & 3] = v, _ => return },
            Chip::Janggun => match at { 0x4000 => m[2] = v, 0x6000 => m[3] = v, 0x8000 => m[0] = v, 0xA000 => m[1] = v, 0xFFFE => (m[2], m[3]) = (v << 1 & 255, v << 1 & 255 | 1), 0xFFFF => (m[0], m[1]) = (v << 1 & 255, v << 1 & 255 | 1), _ => return },
            Chip::Msx | Chip::Nemesis => if at < 4 { m[at as usize] = v } else { return },
            Chip::Multi8 => if at < 0x400 { m[[0, 2, 1, 3][at as usize >> 8]] = v } else { return },
            Chip::Multi4x8 => if at == 0x2000 { *m = [v ^ 0x1D, v ^ 0x1C, v ^ 0x1F, v ^ 0x1E] } else { return },
            Chip::Zemina4x8 => if at == 0x8000 { let v = if m[3] == 0xFF { v ^ 0x22 } else { v }; *m = [v ^ 3, v ^ 2, v ^ 1, v] } else { return },
            Chip::Multi16 => match at { 0x3FFE => m[1] = v, 0x7FFF => m[2] = v, 0xBFFF => m[3] = (m[1] & 0x30) + v, _ => return },
            Chip::Multi2x16 => if at == 0xFFFE { m[0] = v >> 5 & 3; (m[1], m[2]) = if m[0] & 2 != 0 { (v & 0x1E, v & 0x1E | 1) } else { (0, v & 0x1F) } } else { return },
            Chip::Multi2x16b => if at == 0xBFFC { m[0] = v >> 6; (m[1], m[2]) = match m[0] { 0 => (v & 0x3E, v & 0x3E | 1), 1 => (v & 0x3F, v & 0x3F), _ => (0x20, v & 0x3F) } } else { return },
            Chip::Mega => {
                let few = if m[0] >= 0x20 { 0x1F } else { 0x0F };
                match at & 0xBFEF { 0xBFE5 => *m = [v << 1, v << 1, (v << 1) + 1, (v << 1) + 1], 0xBFEE => m[2] = m[0] + (v & few), 0xBFEF => m[3] = m[0] + (v & few), _ => return }
            }
            Chip::MegaB => match at { 0xFFF0 => *m = [v << 1, v << 1, (v << 1) + 1, v << 1], 0xFFFE => m[2] = m[0] + (v & 15), 0xFFFF => m[3] = m[0] + (v & 15), _ => return },
            Chip::Multi32 => if at == 0x2000 { m[0] = v } else { return },
            Chip::Hicom => if at == 0xFFFF { m[0] = v } else { return },
            Chip::Multi32x16 => match at { 0xFFF3 => { m[1] = m[1] & 14 | v & 1; m[0] = m[0] & 0x20 | v >> 1 & 0x1F; } 0xFFFC => { m[1] = m[1] & 1 | v >> 4 & 14; m[0] = m[0] & 0x1F | (v & 0x10) << 1; } _ => return },
            Chip::Zemina => if at == 0 { let w = ((v ^ 0xF0) & 0xF0) >> 3; (m[2], m[3]) = if w == 0 { (1, 1) } else { (w, w + 1) } } else { return },
            Chip::Hwasung => if at == 0x2000 { (m[2], m[3]) = if v & 1 != 0 { (3, 4) } else { (1, 2) } } else { return },
        }
        self.banks();
    }

    // ---- Time ----
    fn lines(&self) -> u32 { if self.pal { 313 } else { 262 } }
    /// Clocks of a line: the last one holds what the player gives to the processor.
    fn long(&self, line: u32) -> u64 { if line + 1 == self.lines() { LINE * (1 + self.boost as u64) } else { LINE } }
    /// Everything due by now.
    fn sync(&mut self) {
        loop {
            let n = self.long(self.io.line);
            if self.cpu.cyc < self.io.line_at + n { break; }
            self.io.line_at += n;
            self.io.hidden += n - LINE;
            self.io.line = if self.io.line + 1 >= self.lines() { 0 } else { self.io.line + 1 };
            let y = self.io.line;
            if y == 0 { self.io.scroll = self.io.v[9]; self.io.tall = self.tall(); }
            let last = self.io.tall;
            if y <= last { if self.io.count == 0 { self.io.count = self.io.v[10] as u32; self.io.hint = 1; } else { self.io.count -= 1; } } else { self.io.count = self.io.v[10] as u32; }
            if y < last { self.line(y as usize); }
            if y == last + 1 { self.io.status |= 0x80; self.io.frame += 1; }
        }
    }
    fn asked(&self) -> bool { self.io.status & 0x80 != 0 && self.io.v[1] & 0x20 != 0 || self.io.hint != 0 && self.io.v[0] & 0x10 != 0 }
    /// Time of the start of a line that comes, at most one picture away.
    fn when(&self, y: u32) -> u64 { let io = &self.io; let n = self.lines(); if y > io.line { io.line_at + (y - io.line) as u64 * LINE } else { io.line_at + (n - io.line + y) as u64 * LINE + self.long(n - 1) - LINE } }
    /// When the processor must stop: the end of the picture, or an interrupt it would take.
    fn plan(&mut self) {
        let mark = self.io.tall + 1;
        let mut next = self.when(mark);
        if self.cpu.ime != 0 {
            if self.asked() { next = 0; }
            else if self.io.v[0] & 0x10 != 0 {
                let y = if self.io.line < self.io.tall { self.io.line + 1 + self.io.count } else { self.io.v[10] as u32 };
                if y <= self.io.tall { next = next.min(self.when(y)); }
            }
        }
        self.cpu.next = next;
    }
    fn interrupt(&mut self, to: u16, time: u64) {
        let back = self.cpu.key as u16;
        let sp = self.cpu.sp;
        (self.cpu.halt, self.cpu.ime) = (0, 0);
        self.cpu.sp = sp.wrapping_sub(2);
        self.cpu.cyc += time;
        self.cpu.count = self.cpu.count.wrapping_add(1);
        self.write(sp.wrapping_sub(1), (back >> 8) as u8);
        self.write(sp.wrapping_sub(2), back as u8);
        self.cpu.key = to as u32 | self.cpu.banks[to as usize >> 10];
    }

    // ---- Picture, seen from the processor ----
    fn command(&mut self, v: u8) {
        let io = &mut self.io;
        if io.half == 0 { io.half = 1; io.addr = io.addr & 0x3F00 | v as u32; return; }
        io.half = 0;
        io.addr = io.addr & 0xFF | (v as u32 & 63) << 8;
        io.what = v as u32 >> 6;
        match io.what {
            0 => { io.ahead = self.mem[VRAM + io.addr as usize] as u32; io.addr = io.addr + 1 & 0x3FFF; }
            2 => {
                let (r, value) = (v as usize & 15, io.addr as u8);
                if r > 10 { return; }
                self.catch_up();
                self.io.v[r] = value;
                if matches!(r, 0 | 1 | 10) && self.cpu.next != 0 { self.plan(); }
            }
            _ => {}
        }
    }
    fn data(&mut self, v: u8) {
        // Most of it goes there while nothing is drawn.
        if self.cpu.cyc >= self.io.line_at + LINE { self.catch_up(); }
        let io = &mut self.io;
        (io.half, io.ahead) = (0, v as u32);
        if io.what == 3 { let k = io.addr as usize & 31; io.cram[k] = v; self.inks[k] = vdp::color(v); } else { self.mem[VRAM + io.addr as usize] = v; }
        io.addr = io.addr + 1 & 0x3FFF;
    }
    fn vertical(&self) -> u8 {
        let l = self.io.line;
        (if self.pal { match self.io.tall { 192 if l > 242 => l - 57, 224 if l > 258 => l - 57, 240 if l > 266 => l - 57, _ => l } }
        else { match self.io.tall { 192 if l > 218 => l - 6, 224 if l > 234 => l - 6, _ => l } }) as u8
    }
    /// Dot of the beam on its line; from 256 on, outside of the picture.
    fn beam(&self) -> u32 { ((self.cpu.cyc - self.io.line_at).min(LINE - 1) as u32 * 3 / 2 + 266) % 342 }
    fn horizontal(&self) -> u8 { let p = self.beam() / 2; (if p <= 0x93 { p } else { p + 0xE9 - 0x94 }) as u8 }

    // ---- Ports ----
    pub fn output(&mut self, port: u8, v: u8) {
        match port & 0xC1 {
            0x00 => if self.kind.bios { self.io.memory = v; self.banks(); },
            0x01 => {
                // A line that rises keeps the place of the beam.
                let level = |v: u8, dir: u8, bit: u8| v & dir != 0 || v & bit != 0;
                let old = std::mem::replace(&mut self.io.sockets, v);
                for (dir, bit) in [(2, 0x20), (8, 0x80)] { if !level(old, dir, bit) && level(v, dir, bit) { self.catch_up(); self.io.latched = self.horizontal(); } }
                if (old ^ v) & 0x20 != 0 && self.kind.plug == Plug::Ball { self.turn_ball(); }
            }
            0x40 | 0x41 => { self.catch_up(); self.sound(); self.psg.write(v); }
            0x80 => self.data(v),
            0x81 => self.command(v),
            _ if self.fm && self.kind.fm => match port {
                0xF0 => { self.catch_up(); self.sound(); self.psg.fm_select(v); }
                0xF1 => { self.catch_up(); self.sound(); self.psg.fm_write(v); }
                0xF2 => { self.catch_up(); self.sound(); self.io.mix = v & 3; self.psg.mix = v as u32 & 3; }
                _ => {}
            },
            _ => {}
        }
    }
    pub fn input(&mut self, port: u8) -> u8 {
        match port & 0xC1 {
            0x40 => { self.timed(); self.vertical() }
            0x41 => { self.cpu.timed = 1; self.io.latched }
            0x80 => { self.cpu.timed = 1; let io = &mut self.io; io.half = 0; let v = io.ahead as u8; io.ahead = self.mem[VRAM + io.addr as usize] as u32; io.addr = io.addr + 1 & 0x3FFF; v }
            0x81 => {
                self.timed();
                let v = self.io.status;
                (self.io.status, self.io.hint, self.io.half) = (v & 0x1F, 0, 0);
                if self.cpu.next != 0 { self.plan(); }
                if self.io.v[0] & 4 != 0 { v | 0x1F } else { v }
            }
            0xC0 if port == 0xF2 && self.fm && self.kind.fm => self.io.mix,
            0xC0 => self.first(),
            0xC1 => self.second(),
            _ => 0xFF,
        }
    }
    fn timed(&mut self) { self.cpu.timed = 1; self.catch_up(); }
    /// `sync`, from an instruction: the picture may end in the middle of it, and then so does this turn.
    fn catch_up(&mut self) { let f = self.io.frame; self.sync(); if self.io.frame != f { self.cpu.next = 0; } else if self.cpu.next != 0 { self.plan(); } }

    // ---- Hands of the players ----
    /// Port DC: the first pad, and half of the second.
    fn first(&mut self) -> u8 {
        let k = self.io.pressed;
        // From up, down, left, right and two buttons, for each.
        let mut v = !k as u8;
        match self.kind.plug {
            Plug::Paddle => {
                self.cpu.timed = 1;
                let x = self.io.stick[0].min(255) as u8;
                self.io.turn ^= 1;
                v = v & 0xD0 | if self.io.turn != 0 { x & 15 } else { x >> 4 | 0x20 };
            }
            Plug::Ball => {
                self.cpu.timed = 1;
                let [x, y] = self.io.ball.map(|d| d as u8);
                v = v & 0xF0 | match self.io.turn { 1 => x >> 4, 2 => x & 15, 3 => y >> 4, _ => y & 15 };
            }
            _ => {}
        }
        if self.io.sockets & 1 == 0 { v = v & 0xDF | (self.io.sockets & 0x10) << 1; }
        v
    }
    /// Port DD: the other half, and what guns see.
    fn second(&mut self) -> u8 {
        let mut v = !(self.io.pressed >> 8) as u8 & 15 | 0x30;
        if self.io.sockets & 4 == 0 { v = v & 0xF7 | (self.io.sockets & 0x40) >> 3; }
        for (dir, bit, seen) in [(2, 0x20, 0x40), (8, 0x80, 0x80)] {
            let up = if self.io.sockets & dir == 0 { (self.io.sockets & bit != 0) != self.japan } else { true };
            if up { v |= seen; }
        }
        if self.kind.plug == Plug::Gun && self.io.sockets & 2 != 0 {
            self.timed();
            let [x, y] = self.aim;
            let near = (self.io.line as i32 - y).abs() < 5;
            let beam = self.beam() as i32;
            if x >= 0 && near && beam < 300 && beam >= x { v &= !0x40; self.io.latched = self.column(x); }
        }
        v
    }
    fn column(&self, x: i32) -> u8 { ((x + self.kind.gun) / 2) as u8 }
    /// The ball is read by quarters, one for each move of a line; a long rest starts again.
    fn turn_ball(&mut self) {
        if self.cpu.cyc > self.io.spin + 4000 { self.io.turn = 0; self.io.ball = self.io.stick.map(|v| v as i32); self.io.stick = [0; 2]; }
        self.io.spin = self.cpu.cyc;
        self.io.turn = self.io.turn % 4 + 1;
    }
    /// Once for each picture: what the mouse, or the arrows, did to the paddle or the ball.
    fn hands(&mut self) {
        let k = self.io.pressed;
        let way = |less: u32, more: u32| (k >> more & 1) as i32 - (k >> less & 1) as i32;
        match self.kind.plug {
            // The light it sees marks its column, even for a game that reads nothing else.
            Plug::Gun => if self.aim[0] >= 0 { self.io.latched = self.column(self.aim[0]); },
            Plug::Paddle => { let x = self.io.stick[0] as i32 + way(2, 3) * 5 + self.moved[0]; self.io.stick[0] = x.clamp(0, 255) as u32; }
            Plug::Ball => for (a, d) in [(0, way(2, 3)), (1, way(0, 1))] { let v = self.io.stick[a] as i32 - d * 6 - self.moved[a]; self.io.stick[a] = v.clamp(-120, 120) as u32; },
            _ => {}
        }
    }

    // ---- Sound and picture for the player ----
    fn sound(&mut self) {
        let now = self.io.line_at + (self.cpu.cyc - self.io.line_at).min(LINE) - self.io.hidden;
        let (pcm, level) = (&mut self.pcm, &mut self.level);
        self.psg.run(now, |s| if pcm.len() < psg::ROOM { pcm.push([level.take(s); 2]); });
    }
    /// Games with glasses show each eye in turn.
    fn see(&mut self) {
        if !self.kind.glasses || self.glasses == 0 || self.skip { return; }
        let eye = self.io.eye as usize;
        self.eyes[eye].copy_from_slice(&self.dots);
        let [a, b] = &self.eyes;
        if self.glasses == 1 { for ((o, &l), &r) in self.shown.iter_mut().zip(b).zip(a) { *o = l & 0xFF0000 | r & 0xFFFF; } } else { self.shown.copy_from_slice(a); }
    }
    pub fn source(&self) -> crate::filter::Source<'_> {
        let left = if self.crop && self.io.v[0] & 0x20 != 0 { 8 } else { 0 };
        crate::filter::Source { dots: if self.kind.glasses && self.glasses != 0 { &self.shown } else { &self.dots }, stride: W, sub: W, left, w: W - left, h: self.io.tall as usize, scale: &SCALE }
    }

    // ---- Native code ----
    /// Translates everything reachable before the game starts.
    fn explore(&mut self) {
        let before = self.jit.count;
        let mut todo: Vec<u32> = (0..8).map(|k| k * 8).chain([0x66]).map(|k| k | self.cpu.banks[0]).collect();
        let mut seen = std::collections::HashSet::new();
        let m: *mut Sms = self;
        while let Some(key) = todo.pop() {
            if self.jit.count - before > 40_000 { break; }
            // Elsewhere: the bank there at the start is the best guess.
            let key = if key & ELSEWHERE != 0 { let at = key & 0xFFFF; at | self.cpu.banks[at as usize >> 10] } else { key };
            if key >> 16 >= CART || !seen.insert(key) || self.jit.known(key) { continue; }
            unsafe { let mem = &raw mut (*m).mem as *mut u8; (*m).jit.get(key, mem, |j, a| (*m).translate(j, a, key, &mut todo)); }
        }
        self.odd = false;
        self.early = self.jit.count - before;
    }
    fn translate(&mut self, j: &mut Jit, a: &mut Asm, key: u32, out: &mut Vec<u32>) -> (Option<u32>, u32) {
        let start = key as u16;
        let edge = self.edge(start);
        // The page of the key, which may not be the one there now.
        let page = (key >> 16 & 0x1FFF) as usize;
        let base = |at: u16| (page + (at as usize >> 13)).wrapping_sub(start as usize >> 13).wrapping_mul(0x2000) + (at as usize & 0x1FFF);
        let code = |at: u16| match edge { Some((low, top)) if (low..=top).contains(&at) => self.pokes.iter().filter(|p| p.at == at).fold(self.rom.get(base(at)).copied().unwrap_or(0xFF), |v, p| p.over(v)), _ => self.peek(at) };
        let len = z80::translate(self.bus, j, a, key, &code, edge, &self.cpu.banks, out);
        if edge.is_some() { return (None, len); }
        let place = self.map.rd[start as usize >> 10].wrapping_add(start as usize).wrapping_sub(self.mem.as_ptr() as usize);
        (Some(place as u32), len.min(0x2000 - (start as u32 & 0x1FFF)))
    }

    // ---- Saved states ----
    /// Processor, registers and sound: everything between the marks and the memory map.
    pub fn parts(&mut self) -> &mut [u8] {
        let (from, to) = (std::mem::offset_of!(Sms, cpu), std::mem::offset_of!(Sms, map));
        // Sound: plain numbers side by side, allocated zeroed; whoever writes there puts back what was read.
        unsafe { std::slice::from_raw_parts_mut((self as *mut Sms as *mut u8).add(from), to - from) }
    }
    /// After `mem` and `parts` were put back.
    pub fn restored(&mut self) { self.remap(); self.cpu.next = 0; }
    pub fn battery(&mut self) -> &mut [u8] { &mut self.mem[KEPT..KEPT + ROOM] }
    /// Memory in the order of RetroAchievements.
    pub fn seen(&self, at: u32) -> u8 { self.mem.get(at as usize).copied().filter(|_| (at as usize) < VRAM).unwrap_or(0) }
}

#[cfg(test)]
impl Console {
    /// Native code alone, until `goal` or a little before.
    pub fn hop(&mut self, goal: u64, one: bool) {
        let m = self.0;
        let mut out = vec![];
        unsafe {
            (*m).cpu.next = goal;
            loop {
                let (key, before) = ((*m).cpu.key, (*m).cpu.cyc);
                let k = if one { key | STEP } else { key };
                (*m).jit.run(k, &raw mut (*m).mem as *mut u8, |j, a| (*m).translate(j, a, k, &mut out));
                if one || (*m).cpu.next == 0 || (*m).cpu.cyc == before { return; }
            }
        }
    }
}

/// What is due, then native code until the next event.
/// Raw pointers throughout: the native code changes the machine behind the compiler's back.
unsafe fn run(m: *mut Sms, out: &mut Vec<u32>) {
    let f = (*m).io.frame;
    (*m).sync();
    if (*m).io.frame != f { return; }
    if (*m).fresh { (*m).fresh = false; (*m).jit.flush(); (*m).marks.fill(0); }
    if (*m).cpu.ime == 1 && (*m).asked() {
        (*m).cpu.iff2 = 0;
        if (*m).cpu.im == 2 { let v = ((*m).cpu.i as u16) << 8 | 0xFF; let to = (*m).peek(v) as u16 | ((*m).peek(v.wrapping_add(1)) as u16) << 8; (*m).interrupt(to, 19); } else { (*m).interrupt(0x38, 13); }
    }
    let two = (*m).cpu.ime == 2;
    (*m).plan();
    if two && (*m).cpu.next == 0 { (*m).cpu.next = u64::MAX; }
    if (*m).cpu.halt != 0 { let c = &mut (*m).cpu; let n = (c.next - c.cyc.min(c.next)).next_multiple_of(4); c.cyc += n; c.count = c.count.wrapping_add(n as u32 / 4); return; }
    let go = |key: u32, out: &mut Vec<u32>| {
        let mem = &raw mut (*m).mem as *mut u8;
        out.clear();
        (*m).jit.run(key, mem, |j, a| (*m).translate(j, a, key, out));
    };
    while (*m).cpu.cyc < (*m).cpu.next {
        let (key, before) = ((*m).cpu.key, (*m).cpu.cyc);
        // The instruction after EI always runs.
        if two { go(key | STEP, out); if (*m).cpu.ime == 2 { (*m).cpu.ime = 1; } return; }
        if (*m).step { go(key | STEP, out); continue; }
        go(key, out);
        // Too close to the next event for the whole block.
        if (*m).cpu.cyc == before && (*m).cpu.next > before { go((*m).cpu.key | STEP, out); }
    }
}
