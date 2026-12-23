//! Without a window: speed, a picture of what the game shows, and signs that it runs.
use crate::{console::Console, zip::{Entry, Library, Place}};
use std::{collections::HashSet, path::Path, time::Instant};

/// Button 1 now and then, button 2, then right.
fn demo(f: u32) -> u32 {
    if f < 100 { 0 } else if f % 128 < 6 { 1 << 4 } else if (64..70).contains(&(f % 128)) { 1 << 5 } else if f > 1200 && f % 50 < 30 { 1 << 3 | (f % 100 < 20) as u32 } else { 0 }
}
pub fn open(path: &str) -> Result<Console, String> {
    let p = Path::new(path);
    Entry { name: p.file_stem().unwrap_or_default().to_string_lossy().into(), kind: 0, place: Place::File(p.into()), patch: None }.open()
}
/// --many: lines "pictures<tab>image.bmp<tab>game" from the standard input, one answer for each.
pub fn many() {
    for l in std::io::stdin().lines().map_while(Result::ok) {
        if let [n, image, game] = l.split('\t').collect::<Vec<_>>()[..] { run(game, n.parse().unwrap_or(3600), Some(image)); }
    }
}
/// The picture as large as the games make it.
fn bmp(c: &Console) -> Vec<u8> {
    let s = c.source();
    let mut o = b"BM".to_vec();
    for v in [54 + (s.w * s.h * 4) as u32, 0, 54, 40, s.w as u32, s.h as u32, 1 | 32 << 16, 0, (s.w * s.h * 4) as u32, 0, 0, 0, 0] { o.extend(v.to_le_bytes()); }
    for y in (0..s.h).rev() { for x in 0..s.w { o.extend(s.small(x, y, s.w, s.h).to_le_bytes()); } }
    o
}
fn sum(d: &[u8]) -> u64 { d.iter().fold(0xCBF2_9CE4_8422_2325, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01B3)) }

/// --bench <game> [pictures] [image.bmp]
pub fn run(path: &str, n: u32, image: Option<&str>) {
    let title = Path::new(path).file_stem().unwrap_or_default().to_string_lossy();
    let t = Instant::now();
    let mut c = match open(path) { Ok(c) => c, Err(e) => return println!("{title}\tREFUSE\t{e}") };
    let load = t.elapsed().as_secs_f64() * 1000.0;
    let mut best = (0, vec![]);
    let (mut seen, mut loud, mut ms, mut slow) = (HashSet::new(), 0, 0.0, 0f64);
    // Some games restart whenever a button is pressed: those that show nothing are left alone the second time.
    for quiet in [false, true] {
        if quiet { c.reset(); }
        ms = 0.0;
        for f in 0..n {
            let t = Instant::now();
            c.play(if quiet { 0 } else { demo(f) }, false);
            let t = t.elapsed().as_secs_f64() * 1000.0;
            ms += t;
            slow = slow.max(t);
            if f % 30 == 29 {
                let some = || c.dots.iter().step_by(61);
                seen.insert(some().fold(0u64, |h, &d| (h ^ d as u64).wrapping_mul(0x100_0000_01B3)));
                loud += c.pcm.iter().any(|s| s[0].unsigned_abs() > 300) as u32;
                let colors = some().collect::<HashSet<_>>().len();
                if colors >= best.0 { best = (colors, bmp(&c)); }
            }
        }
        if best.0 > 2 && seen.len() > 1 { break; }
    }
    if let Some(p) = image { let _ = std::fs::write(p, &best.1); }
    println!("{title}\tOK\tvitesse={:.0} couleurs={} scenes={} son={loud} blocs={} avance={} chargement={load:.1} pire={slow:.1} key={:08x} puce={:?}", n as f64 * 1000.0 / ms, best.0, seen.len(), c.jit.count, c.early, c.cpu.key, c.kind.chip);
}
/// --list <folder>: every game.
pub fn list(dir: &str) { for g in Library::scan(Path::new(dir)).games { if let Place::File(p) = &g.place { println!("{}", p.display()); } } }

/// --check: games from the standard input. Do whole blocks and single instructions give the same console, picture after picture?
/// And does it go on the same way after a saved state?
pub fn check() {
    for path in std::io::stdin().lines().map_while(Result::ok) {
        let two = || -> Result<_, String> { Ok((open(&path)?, open(&path)?)) };
        let (mut a, mut b) = match two() { Ok(v) => v, Err(e) => { println!("REFUSE\t{path}\t{e}"); continue; } };
        b.step = true;
        let mut state = vec![];
        let mut said = "OK".to_string();
        for f in 0..900 {
            a.play(demo(f), false);
            b.play(demo(f), false);
            if f == 700 { state = a.save(); }
            // Flags nobody reads are not worked out, but an interrupt may still push them: a few bytes of the stack differ.
            let odd = a.mem.iter().zip(&b.mem).filter(|(a, b)| a != b).count();
            if odd > 24 || a.dots != b.dots || a.pcm != b.pcm || a.cpu.cyc != b.cpu.cyc { said = format!("DIFFERENT image {f} memoire {odd} son {} temps {} {}", a.pcm != b.pcm, a.cpu.cyc, b.cpu.cyc); break; }
        }
        if said == "OK" {
            let end = sum(&a.mem[0xA000..]);
            let mut c = open(&path).unwrap();
            for (c, who) in [(&mut a, "ETAT"), (&mut c, "ETAT NEUF")] {
                if let Err(e) = c.load(&state) { said = format!("{who} {e}"); break; }
                for f in 701..900 { c.play(demo(f), f % 2 == 0); }
                if sum(&c.mem[0xA000..]) != end { said = who.into(); }
            }
        }
        println!("{said}\t{path}");
    }
}
