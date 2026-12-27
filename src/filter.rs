//! From the dots of the console to the picture in the window: sharp dots, smooth edges (xBR), or the lines of a tube television.

use crate::lang::tr;
use std::sync::{mpsc, OnceLock};

/// The same work, eight numbers at a time on processors that can.
macro_rules! wide { ($(#[$m:meta])* $v:vis fn $name:ident($($a:ident: $t:ty),* $(,)?) $body:block) => {
    $(#[$m])*
    #[inline]
    $v fn $name($($a: $t),*) {
        #[inline(always)]
        fn any($($a: $t),*) $body
        #[target_feature(enable = "avx2")]
        unsafe fn eight($($a: $t),*) { any($($a),*) }
        if std::is_x86_feature_detected!("avx2") { unsafe { eight($($a),*) } } else { any($($a),*) }
    }
} }
pub(crate) use wide;

pub fn names() -> [&'static str; 5] { [tr("Pixels nets", "Sharp pixels"), tr("Lissé (xBR)", "Smooth (xBR)"), tr("Télé cathodique", "CRT television"), tr("Écran LCD", "LCD screen"), tr("Télé bombée", "Curved television")] }
pub const SMOOTH: u8 = 1;
pub const TUBE: u8 = 2;
pub const GRID: u8 = 3;
/// On a graphics card only; otherwise the flat one.
pub const CURVED: u8 = 4;
/// How much the smooth filter rounds the edges, out of 256.
pub fn forces() -> [(&'static str, u32); 3] { [(tr("Léger", "Light"), 96), (tr("Moyen", "Medium"), 176), (tr("Fort", "Strong"), 256)] }

/// A picture whose lines may hold more dots than their width: line `y` starts at `y * stride`, `scale` gives its dots
/// for each column and its rows, `sub` apart.
pub struct Source<'a> { pub dots: &'a [u32], pub stride: usize, pub sub: usize, pub left: usize, pub w: usize, pub h: usize, pub scale: &'a [(u8, u8)] }
impl Source<'_> {
    fn row(&self, y: usize, sub: usize) -> &[u32] { let a = self.scale[y].0 as usize; &self.dots[y * self.stride + sub * self.sub + self.left * a..][..self.w * a] }
    /// The dot at a place counted in 256ths.
    fn at(&self, x: usize, y: usize) -> u32 { let y = (y >> 8).min(self.h - 1); let a = self.scale[y].0 as usize; self.row(y, 0)[(x * a >> 8).min(self.w * a - 1)] }
    /// The same picture much smaller, or at most as large: the mean of four dots for each.
    pub fn small(&self, x: usize, y: usize, w: usize, h: usize) -> u32 {
        let (px, py) = (|k: usize| (4 * x + k) * self.w * 64 / w, |k: usize| (4 * y + k) * self.h * 64 / h);
        let two = |a: u32, b: u32| ((a ^ b) & 0xFEFEFE) / 2 + (a & b);
        two(two(self.at(px(1), py(1)), self.at(px(3), py(1))), two(self.at(px(1), py(3)), self.at(px(3), py(3))))
    }
}

/// `n` 256ths of `b` in `a`.
#[inline(always)]
pub const fn blend(a: u32, b: u32, n: u32) -> u32 {
    let (m, k) = (0xFF00FF, 256 - n);
    ((a & m) * k + (b & m) * n >> 8) & m | ((a >> 8 & m) * k + (b >> 8 & m) * n) & !m & 0xFFFFFF
}

/// A part of the work for a thread that waits for it.
pub type Job = Box<dyn FnOnce() + Send>;
/// Threads that last as long as the program: up to four pairs of hands with the caller.
pub fn helpers() -> &'static [mpsc::Sender<Job>] {
    static ALL: OnceLock<Vec<mpsc::Sender<Job>>> = OnceLock::new();
    ALL.get_or_init(|| (1..std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 4)).map(|_| {
        let (to, jobs) = mpsc::channel::<Job>();
        std::thread::spawn(move || for f in jobs { f(); });
        to
    }).collect())
}
/// Works on several lines at once: `f` gets a part of `out`, with the number of its first piece, `size` long.
pub fn share(out: &mut [u32], size: usize, f: impl Fn(usize, &mut [u32]) + Sync) {
    let part = (out.len() / size).div_ceil(helpers().len() + 1).max(1);
    let (done, end) = mpsc::channel();
    let mut parts = out.chunks_mut(part * size).enumerate();
    let first = parts.next();
    let mut sent = 0;
    for ((k, p), h) in parts.zip(helpers()) {
        let (f, done) = (&f, done.clone());
        let job: Box<dyn FnOnce() + Send + '_> = Box::new(move || { f(k * part, p); let _ = done.send(()); });
        // Sound: every job is waited for below, before what it borrows goes away; a panic ends the program (panic = abort).
        let job = unsafe { std::mem::transmute::<Box<dyn FnOnce() + Send + '_>, Job>(job) };
        h.send(job).expect("fil");
        sent += 1;
    }
    if let Some((_, p)) = first { f(0, p); }
    for _ in 0..sent { end.recv().expect("fil"); }
}

const PAD: usize = 2;
pub struct Filter {
    /// Dots laid one in two become the colour they stand for.
    pub mist: bool,
    /// See `forces`.
    pub force: u32,
    /// One dot for each column, with two more on each side; then whether each line changed.
    from: Vec<u32>, new: Vec<u32>, changed: Vec<bool>, scale: Vec<(u8, u8)>,
    /// The picture before it is fitted to the window, then after, and what they were made for.
    big: Vec<u32>, out: Vec<u32>, made: [usize; 7],
}
impl Default for Filter { fn default() -> Filter { Filter { mist: false, force: 256, from: vec![], new: vec![], changed: vec![], scale: vec![], big: vec![], out: vec![], made: [0; 7] } } }

impl Filter {
    /// Something was drawn over the last picture: the next one is made whole.
    pub fn again(&mut self) { self.made = [0; 7]; }
    /// The picture alone for the graphics card, one dot for each column. None if some lines are finer.
    pub fn plain(&mut self, s: &Source) -> Option<&[u32]> {
        if s.scale[..s.h].iter().any(|&a| a != (1, 1)) { return None; }
        self.new.clear();
        for y in 0..s.h { self.new.extend_from_slice(s.row(y, 0)); }
        if self.mist { melt(&mut self.new, s.w, 0); }
        Some(&self.new)
    }
    /// The picture at the size of the window, `to`, or as large as 1440 lines: its width, height, and dots.
    pub fn apply(&mut self, kind: u8, s: &Source, to: (usize, usize)) -> (usize, usize, &mut [u32]) {
        let (tw, th) = if to.1 > 1440 { (to.0 * 1440 / to.1, 1440) } else { (to.0.max(1), to.1.max(1)) };
        // Too small for lines to be seen.
        let kind = if kind == CURVED { TUBE } else { kind };
        let kind = if kind == TUBE && th < 2 * s.h || kind == GRID && th < 3 * s.h { 0 } else { kind };
        let fine = |y: usize| s.scale[y] != (1, 1);
        let k = if kind == SMOOTH { 4 } else { (0..s.h).map(|y| s.scale[y].0.max(s.scale[y].1)).max().unwrap_or(1) as usize };
        let wide = s.w + 2 * PAD;
        self.new.clear();
        for y in 0..s.h + 2 * PAD {
            let y = y.saturating_sub(PAD).min(s.h - 1);
            let (row, a) = (s.row(y, 0), s.scale[y].0 as usize);
            self.new.extend([row[0]; PAD]);
            if a == 1 { self.new.extend_from_slice(row); } else { self.new.extend(row.iter().step_by(a)); }
            self.new.extend([row[row.len() - 1]; PAD]);
        }
        if self.mist { melt(&mut self.new, wide, PAD); }
        let force = self.force;
        let made = [kind as usize, s.w, s.h, k, tw, th, force as usize];
        // shortcut: the grid is laid over whole pictures, to be laid line by line if it ever costs too much.
        let all = self.made != made || kind == GRID;
        self.made = made;
        self.changed.clear();
        for y in 0..s.h { let near = y * wide..(y + 2 * PAD + 1) * wide; self.changed.push(all || fine(y) || self.scale[y] != s.scale[y] || self.from[near.clone()] != self.new[near]); }
        self.scale = s.scale.to_vec();
        std::mem::swap(&mut self.from, &mut self.new);
        if all { self.big.clear(); self.big.resize(s.w * k * s.h * k, 0); self.out.clear(); self.out.resize(tw * th, 0); }
        let (changed, from) = (&self.changed, &self.from);
        if changed.contains(&true) {
            share(&mut self.big, s.w * k * k, |first, part| for (y, out) in part.chunks_exact_mut(s.w * k * k).enumerate() {
                let y = first + y;
                if !changed[y] { continue; }
                if kind == SMOOTH && !fine(y) { smooth(&from[y * wide..(y + 2 * PAD + 1) * wide], wide, force, out); continue; }
                let (a, b) = (s.scale[y].0 as usize, s.scale[y].1 as usize);
                for (r, line) in out.chunks_exact_mut(s.w * k).enumerate() {
                    let row = if fine(y) { s.row(y, r * b / k) } else { &from[(y + PAD) * wide + PAD..][..s.w] };
                    if a == k { line.copy_from_slice(row); } else { for (o, &c) in line.chunks_exact_mut(k / a).zip(row) { o.fill(c); } }
                }
            });
            fit(&self.big, (s.w * k, s.h * k), s.h, changed, kind == TUBE, (tw, th), &mut self.out);
            if kind == GRID { grid(&mut self.out, (tw, th), (s.w, s.h)); }
        }
        (tw, th, &mut self.out)
    }
}

/// Games draw what lets the light through with dots or columns laid one in two: a television melted them.
/// Eight in a row at least, on two lines or more: letters and drawings are left alone.
/// `pad`: how many times the dots of the sides are repeated.
fn melt(dots: &mut [u32], wide: usize, pad: usize) {
    let turns: Vec<bool> = dots.chunks_exact(wide).flat_map(|l| (0..wide).map(|x| x > pad && x + 1 + pad < wide && l[x - 1] == l[x + 1] && l[x] != l[x - 1])).collect();
    let was = dots.to_vec();
    // The end of a row may be one dot further on the next one.
    let rows = turns.len() / wide;
    let near = |y: usize, x: usize| [y.wrapping_sub(1), y + 1].iter().filter(|&&y| y < rows).any(|&y| turns[y * wide..][x.max(1) - 1..(x + 2).min(wide)].contains(&true));
    for (y, (row, l)) in dots.chunks_exact_mut(wide).zip(was.chunks_exact(wide)).enumerate() {
        let t = &turns[y * wide..][..wide];
        let mut x = 0;
        while x < wide {
            let n = t[x..].iter().take_while(|&&b| b).count();
            if n < 6 { x += n + 1; continue; }
            let end = x + n;
            for i in x..end { if near(y, i) { row[i] = blend(l[i], l[i + 1], 128); } }
            // The first and the last of the row, unless they are part of what is beside.
            if (x == pad + 1 || l[x - 2] != l[x - 1]) && near(y, x) { row[x - 1] = blend(l[x - 1], l[x], 128); }
            if (end + 1 + pad == wide || l[end + 1] != l[end]) && near(y, end - 1) { row[end] = blend(l[end], l[end - 1], 128); }
            x = end + 1;
        }
        for k in 0..pad { (row[k], row[wide - 1 - k]) = (row[pad], row[wide - 1 - pad]); }
    }
}

/// Stretches without steps: Windows would drop or double some lines. Large dots stay sharp, only their edges are mixed.
fn fit(from: &[u32], (w, h): (usize, usize), lines: usize, changed: &[bool], tube: bool, (tw, th): (usize, usize), out: &mut [u32]) {
    // Where dot `t` of `n` falls among `size`, and how far towards the next one (256ths).
    let place = |t: usize, n: usize, size: usize, sharp: bool| {
        let p = ((2 * t + 1) * size * 128 / n).saturating_sub(128);
        let k = if sharp { ((p as i32 & 255) - 128) * (n * 256 / size).max(256) as i32 / 256 + 128 } else { p as i32 & 255 };
        (p >> 8, k.clamp(0, 256) as u32)
    };
    let columns: Vec<_> = (0..tw).map(|x| { let (c, k) = place(x, tw, w, !tube); (c.min(w - 1), (c + 1).min(w - 1), k) }).collect();
    share(out, tw, |first, part| {
        // Rows of the picture already stretched sideways, and which ones they are.
        let mut rows = [vec![0; tw], vec![0; tw]];
        let mut are = [usize::MAX; 2];
        let mut last = None;
        for y in 0..part.len() / tw {
            let n = first + y;
            let (r, k) = place(n, th, h, true);
            let (r, k, next) = if tube { (n * h / th, 0, 0) } else if k == 256 { ((r + 1).min(h - 1), 0, 0) } else { (r, k, (r + 1).min(h - 1)) };
            if !changed[r * lines / h] && (k == 0 || !changed[next * lines / h]) { last = None; continue; }
            // The middle of large dots: the same row again.
            if !tube && k == 0 && last == Some(r) { part.copy_within((y - 1) * tw..y * tw, y * tw); continue; }
            last = (k == 0).then_some(r);
            let mut row = |r: usize, spare: usize| -> usize {
                if let Some(i) = are.iter().position(|&a| a == r) { return i; }
                let i = if are[0] == spare { 1 } else { 0 };
                sideways(&from[r * w..][..w], &columns, &mut rows[i]);
                are[i] = r;
                i
            };
            let a = row(r, next);
            let b = if k != 0 { row(next, r) } else { a };
            let to = &mut part[y * tw..][..tw];
            if tube {
                // Bright in the middle of a line, dark between two.
                let off = ((2 * (n * lines % th) + lines) as i32 - th as i32).unsigned_abs() * 256 / th as u32;
                darken(&rows[a], 256 - (off.min(256) * off.min(256) >> 8) * 150 / 256, to);
            } else if k == 0 { to.copy_from_slice(&rows[a]); } else { between(&rows[a], &rows[b], k, to); }
        }
    });
}
/// Thin dark lines between the dots, as on a screen of liquid crystals.
fn grid(out: &mut [u32], (tw, th): (usize, usize), (w, h): (usize, usize)) {
    // The last column and the last row of each dot.
    let last = |t: usize, n: usize, size: usize| (t + 1) * size / n != t * size / n;
    let columns: Vec<u32> = (0..tw).map(|x| if last(x, tw, w) { 176 } else { 256 }).collect();
    share(out, tw, |first, part| for (k, row) in part.chunks_exact_mut(tw).enumerate() {
        let dim = if last(first + k, th, h) { 176 } else { 256 };
        for (o, &c) in row.iter_mut().zip(&columns) { *o = blend(0, *o, c.min(dim)); }
    });
}
wide! { fn sideways(from: &[u32], columns: &[(usize, usize, u32)], to: &mut [u32]) { for (o, &(a, b, k)) in to.iter_mut().zip(columns) { *o = if k == 0 { from[a] } else { blend(from[a], from[b], k) }; } } }
wide! { fn darken(from: &[u32], light: u32, to: &mut [u32]) { for (o, &a) in to.iter_mut().zip(from) { *o = blend(0, a, light); } } }
wide! { fn between(a: &[u32], b: &[u32], k: u32, to: &mut [u32]) { for ((o, &a), &b) in to.iter_mut().zip(a).zip(b) { *o = blend(a, b, k); } } }

/// The corner studied is the bottom right one; the others come from quarter turns.
const fn turned(mut x: i32, mut y: i32, mut turns: usize) -> (i32, i32) {
    while turns > 0 { (x, y) = (-y, x); turns -= 1; }
    (x, y)
}
const PLACES: [[(usize, usize); 25]; 4] = {
    let (mut t, mut i) = ([[(0, 0); 25]; 4], 0);
    while i < 100 {
        let (x, y) = turned(i % 25 % 5 - 2, i % 25 / 5 - 2, i as usize / 25);
        t[i as usize / 25][i as usize % 25] = ((x + 2) as usize, (y + 2) as usize);
        i += 1;
    }
    t
};
const CELLS: [[usize; 16]; 4] = {
    let (mut t, mut i) = ([[0; 16]; 4], 0);
    while i < 64 {
        let (x, y) = turned(i % 16 % 4 * 2 - 3, i % 16 / 4 * 2 - 3, i as usize / 16);
        t[i as usize / 16][i as usize % 16] = ((y + 3) / 2 * 4 + (x + 3) / 2) as usize;
        i += 1;
    }
    t
};
/// How different two colours look.
#[inline(always)]
fn apart(a: u32, b: u32) -> u32 {
    if a == b { return 0; }
    let d = |at: u32| (a >> at & 255) as i32 - (b >> at & 255) as i32;
    let (r, g, b) = (d(16), d(8), d(0));
    (((299 * r + 587 * g + 114 * b).abs() * 48 + (-169 * r - 331 * g + 500 * b).abs() * 7 + (500 * r - 419 * g - 81 * b).abs() * 6) / 1000) as u32
}
/// One line, four times larger, from itself and two more on each side. Hyllian's xBR: where a slanted edge passes, its
/// corner takes the colour of the other side.
fn smooth(near: &[u32], wide: usize, force: u32, out: &mut [u32]) {
    let d = apart;
    let like = |a: u32, b: u32| d(a, b) < 155;
    let w = wide - 2 * PAD;
    for x in 0..w {
        let near = &near[x..];
        let e = near[2 * wide + 2];
        let mut dots = [e; 16];
        let sides = [near[2 * wide + 3], near[3 * wide + 2], near[2 * wide + 1], near[wide + 2]].map(|c| c != e);
        for turn in 0..4 {
            if !sides[turn] || !sides[(turn + 1) % 4] { continue; }
            let p = |x: usize, y: usize| { let (x, y) = PLACES[turn][y * 5 + x]; near[y * wide + x] };
            let (b, c, dd, f, g, h, i) = (p(2, 1), p(3, 1), p(1, 2), p(3, 2), p(1, 3), p(2, 3), p(3, 3));
            let (f4, i4, h5, i5) = (p(4, 2), p(4, 3), p(2, 4), p(3, 4));
            let along = d(e, c) + d(e, g) + d(i, h5) + d(i, f4) + 4 * d(h, f);
            let across = d(h, dd) + d(h, i5) + d(f, i4) + d(f, b) + 4 * d(e, i);
            if along > across { continue; }
            let ink = if d(e, f) <= d(e, h) { f } else { h };
            let mut put = |k: usize, n: u32| { let o = &mut dots[CELLS[turn][k]]; *o = blend(*o, ink, n * force / 256); };
            let edge = along < across && (!like(f, b) && !like(h, dd) || like(e, i) && !like(f, i4) && !like(h, i5) || like(e, g) || like(e, c));
            if !edge { put(15, 128); continue; }
            let (ke, ki) = (d(f, g), d(h, c));
            let (flat, steep) = (2 * ke <= ki && e != g && dd != g, ke >= 2 * ki && e != c && b != c);
            put(15, 256);
            match (flat, steep) {
                (true, true) => for (k, n) in [(14, 256), (11, 256), (13, 192), (7, 192), (12, 64), (3, 64), (10, 64)] { put(k, n); },
                (true, false) => for (k, n) in [(14, 256), (11, 192), (13, 192), (12, 64), (10, 64)] { put(k, n); },
                (false, true) => for (k, n) in [(11, 256), (14, 192), (7, 192), (3, 64), (10, 64)] { put(k, n); },
                _ => for k in [14, 11] { put(k, 128); },
            }
        }
        for (y, four) in dots.chunks(4).enumerate() { out[y * w * 4 + x * 4..][..4].copy_from_slice(four); }
    }
}

#[test]
fn filters_keep_the_picture() {
    let (w, h) = (256, 224);
    // A white slope on black, then the same with one line of finer dots.
    let mut dots = vec![0u32; w * 4 * h * 4];
    for y in 0..h { for x in 0..y { dots[y * w * 16 + x] = 0xF8F8F8; } }
    let mut scale = vec![(1, 1); h];
    for round in 0..2 {
        for (kind, high) in [(0, 720), (SMOOTH, 720), (SMOOTH, 1080), (TUBE, 1080), (TUBE, 300), (GRID, 1080), (0, 1600)] {
            let mut f = Filter::default();
            let s = Source { dots: &dots, stride: w * 16, sub: w * 4, left: 0, w, h, scale: &scale };
            let (tw, th, out) = f.apply(kind, &s, (high * 4 / 3, high));
            assert!(out.len() == tw * th && th == high.min(1440));
            assert_eq!(out[tw - 1], 0);
            assert!(out.chunks(tw).any(|l| l[1] > 0xF0F0F0));
            if kind == SMOOTH { assert!(out.iter().filter(|&&c| c != 0 && c != 0xF8F8F8).count() > h); }
            // Only what changed is drawn again, with the same result.
            dots[100 * w * 16 + 200] ^= 0x4080C0;
            let s = Source { dots: &dots, stride: w * 16, sub: w * 4, left: 0, w, h, scale: &scale };
            let partial = f.apply(kind, &s, (high * 4 / 3, high)).2.to_vec();
            assert!(partial == Filter::default().apply(kind, &s, (high * 4 / 3, high)).2, "{round} {kind}");
        }
        scale[50] = (4, 2);
    }
    let s = Source { dots: &dots, stride: w * 16, sub: w * 4, left: 0, w, h, scale: &scale };
    assert_eq!((s.small(0, 99, 100, 100), s.small(99, 0, 100, 100)), (0xF8F8F8, 0));
}

#[test]
fn a_lighter_smoothing_stays_nearer_the_dots() {
    let (w, h) = (64, 48);
    let dots: Vec<u32> = (0..w * h).map(|k| if k % w < k / w { 0xF8F8F8 } else { 0 }).collect();
    let s = Source { dots: &dots, stride: w, sub: w, left: 0, w, h, scale: &[(1, 1); 48] };
    let mut f = Filter::default();
    let made = |f: &mut Filter, kind: u8, force: u32| { f.force = force; f.apply(kind, &s, (w * 4, h * 4)).2.to_vec() };
    let sharp = made(&mut f, 0, 256);
    let far = |d: &[u32]| d.iter().zip(&sharp).map(|(&a, &b)| (a & 255).abs_diff(b & 255) as u64).sum::<u64>();
    // The same filter is asked each time: a change of strength draws everything again.
    let [light, medium, strong] = forces().map(|x| made(&mut f, SMOOTH, x.1));
    assert!(0 < far(&light) && far(&light) < far(&medium) && far(&medium) < far(&strong));
    // The usual strength is the strongest, and the other filters do not care.
    assert!(strong == Filter::default().apply(SMOOTH, &s, (w * 4, h * 4)).2 && made(&mut f, 0, 96) == sharp);
}

#[test]
fn mist_melts_and_letters_stay() {
    let (w, a, b) = (24, 0x0000FF, 0x00FF00);
    let mut d = vec![0x111111; w * 8];
    // Chequered from line 2 to 5, a lone row on line 7, three columns of a letter.
    for y in 2..6 { for x in 4..14 { d[y * w + x] = if (x + y) % 2 == 0 { a } else { b }; } for x in [17, 19, 21] { d[y * w + x] = a; } }
    for x in 4..14 { d[7 * w + x] = if x % 2 == 0 { a } else { b }; }
    let was = d.clone();
    melt(&mut d, w, 0);
    for y in 0..8 { for x in 0..w {
        let (now, before) = (d[y * w + x], was[y * w + x]);
        if (2..6).contains(&y) && (4..14).contains(&x) { assert!(matches!(now, 0x007F7F | 0x007F80 | 0x00807F), "{x} {y} {now:06X}"); } else { assert_eq!(now, before, "{x} {y}"); }
    } }
}
