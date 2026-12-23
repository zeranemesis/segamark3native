//! Sound: the four voices of the console, and the FM chip of the Japanese one.
//! Each sample is the mean of what the voices did meanwhile, not a glimpse of it: high notes stay clean.
use crate::fm::Fm;

/// Clocks of the processor for each sample: those of the FM chip, 49716 a second.
const SAMPLE: u32 = 72;
pub const CLOCK: u32 = 3_579_545;
/// Most samples in a picture: 313 lines of 228 clocks, and what an instruction adds.
pub const ROOM: usize = 1100;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Psg {
    at: u64, into: u32,
    tone: [u32; 3], volume: [u32; 4], noise: u32, latch: u32,
    timer: [u32; 4], high: [u32; 4], shift: u32,
    sum: u32,
    /// What the game asked of the FM chip: 0 leaves it asleep.
    pub mix: u32, used: u32,
    fm: Fm,
}
/// Steps of 2 decibels.
const LEVEL: [u32; 16] = [4096, 3254, 2584, 2053, 1631, 1295, 1029, 817, 649, 516, 410, 325, 258, 205, 163, 0];

impl Psg {
    pub fn new() -> Psg { Psg { at: 0, into: 0, tone: [0; 3], volume: [15; 4], noise: 0, latch: 0, timer: [16; 4], high: [0; 4], shift: 0x8000, sum: 0, mix: 0, used: 0, fm: Fm::NEW } }
    pub fn write(&mut self, v: u8) {
        let v = v as u32;
        if v & 0x80 != 0 { self.latch = v >> 4 & 7; }
        let k = self.latch as usize >> 1;
        if self.latch & 1 != 0 { self.volume[k] = v & 15; }
        else if k == 3 { self.noise = v & 7; self.shift = 0x8000; }
        else { self.tone[k] = if v & 0x80 != 0 { self.tone[k] & 0x3F0 | v & 15 } else { self.tone[k] & 15 | (v & 63) << 4 }; }
    }
    pub fn fm_select(&mut self, v: u8) { self.fm.at = v; }
    pub fn fm_write(&mut self, v: u8) { self.used = 1; self.fm.write(v); }
    fn period(&self, k: usize) -> u32 {
        16 * match (k, self.noise & 3) { (3, 3) => self.tone[2].max(1), (3, n) => 16 << n, _ => self.tone[k].max(1) }
    }
    /// Sum of the level of voice `k` over `n` clocks.
    fn span(&mut self, k: usize, n: u32) -> u32 {
        let level = LEVEL[self.volume[k] as usize];
        // Too high to be heard: games play samples with the volume alone.
        if k < 3 && self.tone[k] < 2 { return level * n; }
        let (mut left, mut open) = (n, 0);
        while self.timer[k] <= left {
            if self.on(k) { open += self.timer[k]; }
            left -= self.timer[k];
            self.timer[k] = self.period(k);
            self.high[k] ^= 1;
            if k == 3 && self.high[3] != 0 {
                let bit = if self.noise & 4 != 0 { (self.shift ^ self.shift >> 3) & 1 } else { self.shift & 1 };
                self.shift = self.shift >> 1 | bit << 15;
            }
        }
        self.timer[k] -= left;
        if self.on(k) { open += left; }
        level * open
    }
    fn on(&self, k: usize) -> bool { if k == 3 { self.shift & 1 != 0 } else { self.high[k] != 0 } }
    /// Goes on to clock `to`; `out` gets each sample.
    pub fn run(&mut self, to: u64, mut out: impl FnMut(f32)) {
        while self.at < to {
            let n = ((SAMPLE - self.into) as u64).min(to - self.at) as u32;
            for k in 0..4 { self.sum += self.span(k, n); }
            self.at += n as u64;
            self.into += n;
            if self.into < SAMPLE { continue; }
            let psg = if matches!(self.mix, 0 | 3) { self.sum as f32 / SAMPLE as f32 } else { 0.0 };
            let fm = if self.used == 0 { 0 } else { self.fm.sample() };
            out(psg + if self.mix & 1 != 0 { fm as f32 } else { 0.0 });
            (self.into, self.sum) = (0, 0);
        }
    }
}

/// Removes what never moves: the loudspeaker does not get it either.
#[derive(Default, Clone, Copy)]
pub struct Level(f32);
impl Level { pub fn take(&mut self, v: f32) -> i16 { self.0 += (v - self.0) * 0.0009; ((v - self.0) * 1.6).clamp(-32768.0, 32767.0) as i16 } }

#[test]
fn a_square_has_its_pitch() {
    let mut p = Psg::new();
    for v in [0x8E, 0x0F, 0x90] { p.write(v); } // 254: 440 turns a second
    let (mut n, mut last, mut turns) = (0, 0.0, 0);
    p.run(CLOCK as u64, |s| { n += 1; if last < 2048.0 && s >= 2048.0 { turns += 1; } last = s; });
    assert_eq!(n, 49715);
    assert!((439..=441).contains(&turns), "{turns}");
    // White noise never stops nor repeats soon.
    for v in [0x9F, 0xE4, 0xF0] { p.write(v); }
    let mut seen = std::collections::HashSet::new();
    for _ in 0..30_000 { p.shift = p.shift >> 1 | ((p.shift ^ p.shift >> 3) & 1) << 15; seen.insert(p.shift); }
    assert_eq!(seen.len(), 30_000);
}
