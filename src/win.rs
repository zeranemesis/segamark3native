//! Minimal Win32 front end: no dependency, and nothing written to the disk but settings, saved games and states.
use crate::lang::{tr, trf};
use crate::{art::Art, audio::Short, carts::Plug, cheats, crash, console::{Console, Rewind}, filter::{Filter, Source}, late::Late, mods, net::{self, Ra}, screen, ui::{self, Choice, Config, Game, Input, Launcher, Order, Pause, Screen}, sms::PAUSE, zip::{Entry, Library, Place}};
use std::{sync::mpsc::{channel, Receiver}, ffi::c_void, io::Write as _, mem::size_of, path::{Path, PathBuf}, ptr::null, time::{Duration, Instant}};

const RATE: u32 = 48000;
/// Most samples in a picture: `psg::ROOM` of them at the rate of the sound card.
const ROOM: usize = (crate::psg::ROOM * RATE as usize * 72).div_ceil(CLOCK[1] as usize);

type Ptr = *const c_void;
#[repr(C)]
struct WndClass { style: u32, proc: extern "system" fn(Ptr, u32, usize, isize) -> isize, cls: i32, wnd: i32, inst: Ptr, icon: Ptr, cursor: Ptr, brush: Ptr, menu: *const u16, name: *const u16 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Msg { hwnd: Ptr, msg: u32, w: usize, l: isize, time: u32, x: i32, y: i32 }
#[repr(C)]
struct Dib { size: u32, w: i32, h: i32, planes: u16, bits: u16, comp: u32, image: u32, xp: i32, yp: i32, used: u32, important: u32 }

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(c: *const WndClass) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: Ptr, menu: Ptr, inst: Ptr, p: Ptr) -> Ptr;
    fn DefWindowProcW(h: Ptr, m: u32, w: usize, l: isize) -> isize;
    fn PostQuitMessage(c: i32);
    fn PeekMessageW(m: *mut Msg, h: Ptr, a: u32, b: u32, r: u32) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DestroyWindow(h: Ptr) -> i32;
    fn ShowWindow(h: Ptr, how: i32) -> i32;
    fn GetWindowLongW(h: Ptr, what: i32) -> i32;
    fn SetWindowLongW(h: Ptr, i: i32, v: i32) -> i32;
    fn SetWindowPos(h: Ptr, after: Ptr, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn GetWindowRect(h: Ptr, r: *mut [i32; 4]) -> i32;
    fn MonitorFromWindow(h: Ptr, flags: u32) -> Ptr;
    fn GetMonitorInfoW(m: Ptr, i: *mut Monitor) -> i32;
    fn GetCursorPos(p: *mut [i32; 2]) -> i32;
    fn SetCursorPos(x: i32, y: i32) -> i32;
    fn ClientToScreen(h: Ptr, p: *mut [i32; 2]) -> i32;
    fn SetClassLongPtrW(h: Ptr, what: i32, v: isize) -> isize;
    fn GetClientRect(h: Ptr, r: *mut [i32; 4]) -> i32;
    fn GetDC(h: Ptr) -> Ptr;
    fn ReleaseDC(h: Ptr, dc: Ptr) -> i32;
    fn GetAsyncKeyState(k: i32) -> i16;
    fn GetForegroundWindow() -> Ptr;
    fn LoadCursorW(i: Ptr, n: Ptr) -> Ptr;
    fn SetProcessDPIAware() -> i32;
    fn MessageBoxW(h: Ptr, text: *const u16, title: *const u16, kind: u32) -> i32;
    fn MapVirtualKeyW(code: u32, how: u32) -> u32;
}
#[link(name = "gdi32")]
extern "system" {
    fn GetStockObject(which: i32) -> Ptr;
    fn StretchDIBits(dc: Ptr, x: i32, y: i32, w: i32, h: i32, sx: i32, sy: i32, sw: i32, sh: i32, bits: Ptr, info: *const Dib, usage: u32, rop: u32) -> i32;
    fn SetStretchBltMode(dc: Ptr, m: i32) -> i32;
    fn PatBlt(dc: Ptr, x: i32, y: i32, w: i32, h: i32, rop: u32) -> i32;
}
#[link(name = "winmm")]
extern "system" {
    fn timeBeginPeriod(ms: u32) -> u32;
    fn joyGetPosEx(id: u32, s: *mut Stick) -> u32;
    fn waveOutOpen(h: *mut Ptr, dev: u32, f: *const WaveFormat, cb: usize, inst: usize, flags: u32) -> u32;
    fn waveOutPrepareHeader(h: Ptr, b: *mut WaveHdr, size: u32) -> u32;
    fn waveOutReset(h: Ptr) -> u32;
    fn waveOutClose(h: Ptr) -> u32;
    fn waveOutWrite(h: Ptr, b: *mut WaveHdr, size: u32) -> u32;
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(name: *const u8) -> Ptr;
    fn GetProcAddress(m: Ptr, name: *const u8) -> Ptr;
}
#[repr(C)]
struct Monitor { size: u32, full: [i32; 4], work: [i32; 4], flags: u32, name: [u16; 32] }
unsafe fn monitor(window: Ptr) -> Monitor { let mut m: Monitor = std::mem::zeroed(); m.size = size_of::<Monitor>() as u32; GetMonitorInfoW(MonitorFromWindow(window, 2), &mut m); m }

#[repr(C)]
struct WaveFormat { tag: u16, channels: u16, rate: u32, bytes: u32, align: u16, bits: u16, extra: u16 }
#[repr(C)]
struct WaveHdr { data: *const [i16; 2], len: u32, recorded: u32, user: usize, flags: u32, loops: u32, next: Ptr, reserved: usize }

const BUFFERS: usize = 8;
/// The older way: a queue of buffers; stays silent when the PC has no output.
struct Wave { out: Ptr, hdr: Box<[WaveHdr; BUFFERS]>, pcm: Box<[[[i16; 2]; ROOM]; BUFFERS]>, turn: usize }

impl Wave {
    unsafe fn open() -> Wave {
        let pcm = Box::new([[[0; 2]; ROOM]; BUFFERS]);
        let hdr = Box::new(std::array::from_fn(|i| WaveHdr { data: pcm[i].as_ptr(), len: (ROOM * 4) as u32, recorded: 0, user: 0, flags: 0, loops: 0, next: null(), reserved: 0 }));
        let mut s = Wave { out: null(), hdr, pcm, turn: 0 };
        let f = WaveFormat { tag: 1, channels: 2, rate: RATE, bytes: RATE * 4, align: 4, bits: 16, extra: 0 };
        if waveOutOpen(&mut s.out, u32::MAX, &f, 0, 0, 0) != 0 { s.out = null(); return s; }
        for h in s.hdr.iter_mut() { waveOutPrepareHeader(s.out, h, size_of::<WaveHdr>() as u32); }
        s
    }
    /// Buffers that wait or play: the driver changes the flags on its side.
    unsafe fn queued(&self) -> usize { self.hdr.iter().filter(|h| std::ptr::read_volatile(&h.flags) & 16 != 0).count() }
    unsafe fn play(&mut self, pcm: &[[i16; 2]], volume: u8) {
        if self.out.is_null() || pcm.is_empty() { return; }
        // Nothing left playing: put some silence ahead so that small delays stay inaudible.
        let silence = if self.queued() == 0 { 2 } else { 0 };
        for k in 0..=silence {
            let i = self.turn;
            if std::ptr::read_volatile(&self.hdr[i].flags) & 16 != 0 { return; }
            if k < silence { self.pcm[i] = [[0; 2]; ROOM]; } else { for (o, s) in self.pcm[i].iter_mut().zip(pcm) { *o = s.map(|s| (s as i32 * volume as i32 / 10) as i16); } }
            self.hdr[i].len = pcm.len().min(ROOM) as u32 * 4;
            waveOutWrite(self.out, &mut self.hdr[i], size_of::<WaveHdr>() as u32);
            self.turn = (i + 1) % BUFFERS;
        }
    }
}

/// The driver must let go of the buffers before they are freed.
impl Drop for Wave { fn drop(&mut self) { if !self.out.is_null() { unsafe { waveOutReset(self.out); waveOutClose(self.out); } } } }

/// With little delay, if Windows can; tried again now and then once it failed.
struct Sound { short: Option<Short>, wave: Option<Wave>, again: u32 }
impl Sound {
    unsafe fn play(&mut self, pcm: &[[i16; 2]], volume: u8) {
        if pcm.is_empty() { return; }
        if self.short.is_none() && self.again == 0 { self.short = Short::open(RATE); self.again = 600; }
        self.again = self.again.saturating_sub(1);
        if let Some(s) = &mut self.short {
            self.wave = None;
            if s.play(pcm, volume) { return; }
            (self.short, self.again) = (None, 0);
            return;
        }
        self.wave.get_or_insert_with(|| Wave::open()).play(pcm, volume);
    }
    fn rest(&mut self) { if let Some(s) = &mut self.short { s.rest(); } }
    /// From -1, nearly nothing waits, to 1, too much does.
    unsafe fn ahead(&self) -> f64 {
        if let Some(s) = &self.short { return s.ahead(); }
        match self.wave.as_ref().map_or(0, |w| w.queued()) { 0 | 3 | 4 => 0.0, 1 | 2 => -1.0, _ => 1.0 }
    }
}

#[repr(C)]
#[derive(Default)]
struct PadState { packet: u32, buttons: u16, triggers: [u8; 2], lx: i16, ly: i16, rx: i16, ry: i16 }
/// Any other controller, as Windows has always seen them.
#[repr(C)]
#[derive(Default)]
struct Stick { size: u32, flags: u32, x: u32, y: u32, z: u32, r: u32, u: u32, v: u32, buttons: u32, number: u32, hat: u32, spare: [u32; 2] }
type ReadPad = unsafe extern "system" fn(u32, *mut PadState) -> u32;
/// Buttons as the console counts them for its first player, then those of the menus.
const UP: u16 = 1; const DOWN: u16 = 2; const LEFT: u16 = 4; const RIGHT: u16 = 8; const A: u16 = 16; const B: u16 = 32; const START: u16 = 64; const SELECT: u16 = 128; const L: u16 = 256; const R: u16 = 512;
/// Two pads at most, the first ones that answer: Xbox-compatible ones, looked up at run time so that the program starts
/// without the DLL, or else any other kind. `now`: buttons of each.
/// shortcut: an Xbox pad and one of another kind do not work together, as Windows shows the first ones twice; tell them apart if someone needs both.
struct Pad { read: Option<ReadPad>, wait: [u32; 8], now: [u16; 2],
    /// Every button of each, in the order of `ui::PAD`; how far a stick must go, out of 32768.
    raw: [u16; 2], dead: i32 }

impl Pad {
    unsafe fn open() -> Pad {
        let m = LoadLibraryA(b"xinput9_1_0.dll\0".as_ptr());
        let f = if m.is_null() { null() } else { GetProcAddress(m, b"XInputGetState\0".as_ptr()) };
        Pad { read: if f.is_null() { None } else { Some(std::mem::transmute::<Ptr, ReadPad>(f)) }, wait: [0; 8], now: [0; 2], raw: [0; 2], dead: 12000 }
    }
    /// Once for each picture.
    unsafe fn poll(&mut self) {
        (self.now, self.raw) = ([0; 2], [0; 2]);
        let dead = self.dead;
        let to = |list: &[(u32, u16)], down: u32| list.iter().fold(0, |s, &(bit, b)| if down & bit != 0 { s | b } else { s });
        let mut found = 0;
        for id in 0..8 {
            if found == 2 || id == 4 && found > 0 { return; }
            // Asking for an absent pad is slow: retry every two seconds.
            if self.wait[id] > 0 { self.wait[id] -= 1; continue; }
            let (now, raw) = if id < 4 {
                let mut s = PadState::default();
                if !self.read.is_some_and(|read| read(id as u32, &mut s) == 0) { self.wait[id] = 120; continue; }
                let axis = |v: i16, lo: u16, hi: u16| if (v as i32) < -dead { lo } else if v as i32 > dead { hi } else { 0 };
                (to(&[(0x1000, A), (0x2000, B), (0x4000, A), (0x8000, B), (0x100, L), (0x200, R), (0x20, SELECT), (0x10, START), (1, UP), (2, DOWN), (4, LEFT), (8, RIGHT)], s.buttons as u32)
                    | axis(s.lx, LEFT, RIGHT) | axis(s.ly, DOWN, UP),
                    to(&[(0x1000, 1), (0x2000, 2), (0x4000, 4), (0x8000, 8), (0x100, 16), (0x200, 32), (0x20, 256), (0x10, 512), (0x40, 1024), (0x80, 2048)], s.buttons as u32) | (s.triggers[0] > 100) as u16 * 64 | (s.triggers[1] > 100) as u16 * 128)
            } else {
                let mut s = Stick { size: size_of::<Stick>() as u32, flags: 0xFF, ..Stick::default() };
                if joyGetPosEx(id as u32 - 4, &mut s) != 0 { self.wait[id] = 120; continue; }
                let axis = |v: u32, lo: u16, hi: u16| if (v as i32) < 0x8000 - dead { lo } else if v as i32 > 0x8000 + dead { hi } else { 0 };
                let hat = if s.hat > 35900 { 0 } else { [UP, UP | RIGHT, RIGHT, RIGHT | DOWN, DOWN, DOWN | LEFT, LEFT, LEFT | UP][(s.hat as usize + 2250) / 4500 % 8] };
                (to(&[(1, A), (2, B), (4, A), (8, B), (16, L), (32, R), (256, SELECT), (512, START)], s.buttons) | hat | axis(s.x, LEFT, RIGHT) | axis(s.y, UP, DOWN), s.buttons as u16 & 0xFFF)
            };
            (self.now[found], self.raw[found]) = (now, raw);
            found += 1;
        }
    }
}

extern "system" fn proc(h: Ptr, m: u32, w: usize, l: isize) -> isize {
    if m == 2 { unsafe { PostQuitMessage(0) }; return 0; } // WM_DESTROY
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Where a picture goes in the window: as large as possible, never out of shape.
const fn fit(cw: i32, ch: i32, (a, b): (i32, i32)) -> (i32, i32, i32, i32) {
    let (w, h) = if cw * b > ch * a { (ch * a / b, ch) } else { (cw, cw * b / a) };
    ((cw - w) / 2, (ch - h) / 2, w, h)
}
/// Shape of a picture: menus as they are; the dots of the console are a little wide on a television.
fn shape(s: &Source) -> (i32, i32) { if s.w == ui::PW { (ui::W as i32, ui::H as i32) } else { (8 * s.w as i32, 7 * s.h as i32) } }
const _: () = {
    assert!(matches!(fit(1920, 1080, (2048, 7 * 192)), (137, 0, 1645, 1080)));
    assert!(matches!(fit(600, 1200, (16, 9)), (0, 431, 600, 337)));
};

/// The only folder ever written to: settings, saved games.
pub fn config_path() -> PathBuf {
    match std::env::var_os("APPDATA") { Some(d) => Path::new(&d).join("segamark3native").join("reglages.txt"), None => "segamark3native.txt".into() }
}
fn read_config() -> Config { let c = Config::read(&std::fs::read_to_string(config_path()).unwrap_or_default()); crate::lang::set(c.english); c }
fn write_config(c: &Config) {
    let p = config_path();
    if let Err(e) = write_whole(&p, c.write().as_bytes()) { eprintln!("Reglages non enregistres ({}): {e}", p.display()); }
}

/// Replaces a file in one go: a crash or a power cut leaves the old one or the new one, never half of it.
pub fn write_whole(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
    let mut new = path.as_os_str().to_owned();
    new.push(format!(".{}.tmp", std::process::id()));
    let write = || { let mut f = std::fs::File::create(&new)?; f.write_all(data)?; f.sync_all()?; drop(f); std::fs::rename(&new, path) };
    write().inspect_err(|_| { let _ = std::fs::remove_file(&new); })
}

/// Memory kept by the battery of the cartridge, written while playing by a thread of its own.
struct Battery { path: PathBuf, last: Vec<u8>, job: Option<std::thread::JoinHandle<std::io::Result<()>>>, on: bool }
impl Battery {
    /// `on` stays false when a save exists but cannot be read: it must not be replaced.
    fn open(c: &mut Console, path: PathBuf, game: &Path) -> Battery {
        let none = |e: &std::io::Error| e.kind() == std::io::ErrorKind::NotFound;
        // The save of another program, beside the game, is taken over the first time.
        let mut read = std::fs::read(&path);
        for kind in ["sav", "srm"] { if read.as_ref().is_err_and(none) { read = std::fs::read(game.with_extension(kind)); } }
        let to = c.battery();
        let on = match read { Ok(d) => { let n = d.len().min(to.len()); to[..n].copy_from_slice(&d[..n]); true } Err(e) => none(&e) };
        Battery { path, last: to.to_vec(), job: None, on }
    }
    /// Writes the memory if it changed; false if the previous writing failed.
    fn keep(&mut self, c: &mut Console) -> bool {
        let done = self.job.take().is_none_or(|j| matches!(j.join(), Ok(Ok(()))));
        if !done { self.last.clear(); }
        let now = c.battery();
        if self.on && self.last != now {
            self.last = now.to_vec();
            let (path, data) = (self.path.clone(), self.last.clone());
            self.job = Some(std::thread::spawn(move || write_whole(&path, &data)));
        }
        done
    }
}

/// What a game has of its own.
fn own_path(id: &str) -> PathBuf { config_path().with_file_name("reglages-jeux").join(format!("{id}.txt")) }
/// The settings, and those of the game on the screen if it has some.
fn write_both(c: &Config, id: &str) {
    write_config(c);
    let p = own_path(id);
    if c.own == Some(true) { let _ = write_whole(&p, c.game().as_bytes()); } else if p.exists() { let _ = std::fs::remove_file(p); }
}

fn save_path(id: &str, kind: &str) -> PathBuf { config_path().with_file_name("sauvegardes").join(format!("{id}.{kind}")) }
fn state_path(id: &str, slot: usize) -> PathBuf { save_path(id, &format!("{}.etat", slot + 1)) }
/// The place of the game as it was left, after those of the player.
const LEFT_THERE: usize = ui::SLOTS;
/// The place of the last state saved, among the first `n`.
fn latest(id: &str, n: usize) -> Option<usize> {
    (0..n).filter_map(|k| Some((std::fs::metadata(state_path(id, k)).ok()?.modified().ok()?, k))).max().map(|l| l.1)
}
/// Cheat codes of a game, one on each line.
fn cheats_path(id: &str) -> PathBuf { config_path().with_file_name("triches").join(format!("{id}.txt")) }
/// Size of the pictures kept with the states, whatever the game shows then.
const SHOT: (usize, usize) = (256, 192);
/// A state, then its picture.
fn read_state(id: &str, slot: usize) -> std::io::Result<(Vec<u8>, Vec<u32>)> {
    let mut d = std::fs::read(state_path(id, slot))?;
    let shot = d.split_off(d.len().saturating_sub(SHOT.0 * SHOT.1 * 3)).chunks_exact(3).map(|c| u32::from_le_bytes([c[0], c[1], c[2], 0])).collect();
    Ok((d, shot))
}
fn slots(id: &str) -> ui::Slots {
    std::array::from_fn(|k| {
        let age = std::fs::metadata(state_path(id, k)).ok()?.modified().ok()?.elapsed().unwrap_or_default().as_secs();
        let shot = read_state(id, k).ok()?.1;
        (shot.len() == SHOT.0 * SHOT.1).then_some(ui::Slot { shot, wide: SHOT.0, age })
    })
}

/// Clocks a second in America and Japan, then in Europe.
const CLOCK: [u32; 2] = [crate::psg::CLOCK, 3_546_893];
/// Lines in a picture, times the clocks of each: 59.92 pictures a second, 49.70 in Europe.
fn period(c: &Console) -> Duration { Duration::from_secs_f64([262.0, 313.0][c.pal as usize] * 228.0 / CLOCK[c.pal as usize] as f64) }

/// From the rate of the console to the one of the sound card: each sample is the mean of the time it covers, `step` samples.
struct Mixer { step: f32, left: f32, sum: [f32; 2], out: Vec<[i16; 2]> }
impl Mixer {
    fn step(pal: bool) -> f32 { CLOCK[pal as usize] as f32 / 72.0 / RATE as f32 }
    /// The same when pictures of `own` seconds last `real`: the sound fills just that, a hair more or less as `Sound::ahead` asks.
    fn paced(pal: bool, own: f64, real: f64, ahead: f64) -> f32 { Self::step(pal) * (own / real * (1.0 + 0.002 * ahead)) as f32 }
    fn new() -> Mixer { let step = Self::step(false); Mixer { step, left: step, sum: [0.0; 2], out: Vec::with_capacity(ROOM) } }
    fn run(&mut self, pcm: &[[i16; 2]]) {
        self.out.clear();
        for s in pcm {
            let s = s.map(|v| v as f32);
            let mut more = 1.0;
            if self.left <= 1.0 {
                more -= self.left;
                self.out.push(std::array::from_fn(|k| ((self.sum[k] + s[k] * self.left) / self.step) as i16));
                (self.left, self.sum) = (self.step, [0.0; 2]);
            }
            for k in 0..2 { self.sum[k] += s[k] * more; }
            self.left -= more;
        }
    }
}

struct Window { hwnd: Ptr, dib: Dib,
    /// Without Direct3D, none: the old way of Windows. When to try again after the graphics card went away.
    screen: Option<screen::Screen>, again: Option<Instant>,
    /// Time between two pictures; how many times the screen shows each, 0 when a timer decides; and until when it must.
    period: Duration, every: u32, pace: screen::Pace, free: Option<Instant>, sync: bool, /** When the buttons are read. */ late: Late,
    filter: Filter, kind: u8, sound: Sound, mixer: Mixer, /** Small sounds of the program, over the game. */ voice: Vec<[i16; 2]>,
    pad: Pad, due: Instant, full: bool, place: [i32; 4], /** Pictures shown, and those a second of the screen. */ beat: u32, rate: u32, input: Input, held: u16, held_raw: u16, repeat: u32, pads: ui::PadKeys, keys: ui::Keys,
    /// Message shown over the picture, and for how many more.
    note: (String, u32),
    /// A state being saved or loaded.
    effect: Option<ui::Effect>, ra: Ra, art: Art,
    /// Part of a dot the mouse has moved.
    hand: [f32; 2],
    /// To measure: pictures left, and when each one went; whether the game is given the rate of the screen, whatever it is.
    test: Option<(u32, Vec<Instant>)>, fake: bool,
    /// Filters by Direct3D even without a graphics card; a picture read back from it.
    force: bool, back: Vec<u32>,
    /// Where the mouse was last, in the window.
    cursor: [i32; 2] }

/// Covers the screen; gives where the window was.
unsafe fn fill(hwnd: Ptr) -> [i32; 4] {
    let mut place = [0; 4];
    GetWindowRect(hwnd, &mut place);
    let m = monitor(hwnd);
    // No border; shown or not, as it was.
    SetWindowLongW(hwnd, -16, 0x8000_0000u32 as i32 | GetWindowLongW(hwnd, -16) & 0x1000_0000);
    SetWindowPos(hwnd, null(), m.full[0], m.full[1], m.full[2] - m.full[0], m.full[3] - m.full[1], 0x20);
    place
}

impl Window {
    unsafe fn open(title: &str, full: bool) -> Window {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (class, name) = (wide("segamark3native"), wide(title));
        let dib = Dib { size: 40, w: 0, h: 0, planes: 1, bits: 32, comp: 0, image: 0, xp: 0, yp: 0, used: 0, important: 0 };
        SetProcessDPIAware();
        timeBeginPeriod(1);
        let _ = ui::USUAL_KEYS.set(ui::PLACES.map(|p| usual(p)));
        RegisterClassW(&WndClass { style: 3, proc, cls: 0, wnd: 0, inst: null(), icon: null(), cursor: LoadCursorW(null(), 32512 as Ptr), brush: GetStockObject(4), menu: null(), name: class.as_ptr() });
        let hwnd = CreateWindowExW(0, class.as_ptr(), name.as_ptr(), 0x00CF_0000, 100, 100, 1296, 759, null(), null(), null(), null());
        assert!(!hwnd.is_null(), "fenetre refusee par Windows");
        // At its size before the sound and the pads, which can take two seconds.
        let place = if full { fill(hwnd) } else { [0; 4] };
        ShowWindow(hwnd, 5);
        let (screen, pace) = (screen::Screen::open(hwnd), screen::Pace::new(TICK.as_secs_f64()));
        Window { hwnd, dib, screen, again: None, period: TICK, every: 0, pace, free: None, sync: true, late: Late::new(), filter: Filter::default(), kind: 0, sound: Sound { short: None, wave: None, again: 0 }, mixer: Mixer::new(), voice: vec![], pad: Pad::open(), due: Instant::now(), full, place, beat: 0, rate: 0, input: Input::default(), held: 0, held_raw: 0, repeat: 0, pads: Default::default(), keys: [0; ui::PLACES.len()], note: (String::new(), 0), effect: None, ra: Ra::start(), art: Art::start(config_path().with_file_name("images")), hand: [0.0; 2], test: None, fake: false, force: false, back: vec![], cursor: [0; 2] }
    }

    /// Reads messages into `input`; false once the window is closed.
    unsafe fn poll(&mut self, cfg: &mut Config) -> bool {
        if let Some((left, all)) = &mut self.test { all.push(Instant::now()); if *left == 0 { return false; } *left -= 1; }
        self.input = Input::default();
        let mut m: Msg = std::mem::zeroed();
        while PeekMessageW(&mut m, null(), 0, 0, 1) != 0 {
            let i = &mut self.input;
            match m.msg {
                0x12 => return false, // WM_QUIT
                0x100 | 0x104 => { // WM_KEYDOWN, WM_SYSKEYDOWN
                    // Bit 30: the key was already down.
                    let new = m.l & 1 << 30 == 0;
                    if new { i.key = Some(m.w as u16); }
                    match m.w {
                        0x26 => i.up = true, 0x28 => i.down = true, 0x25 => i.left = true, 0x27 => i.right = true,
                        0x0D if m.msg == 0x104 => cfg.full ^= new, // Alt+Enter
                        0x0D => i.ok |= new, 0x1B => i.back |= new,
                        0x7A => cfg.full ^= new, // F11
                        0x70 => i.toggle |= new, // F1
                        0x09 => i.menu |= new, 0x21 => i.page_up = true, 0x22 => i.page_down = true, 0x08 => i.erase = true,
                        _ => {}
                    }
                }
                // The mouse in the menus. Windows also says that it moved when it did not.
                0x200 | 0x201 | 0x204 => {
                    let at = [m.l as i16 as i32, (m.l >> 16) as i16 as i32];
                    if m.msg != 0x200 || at != self.cursor {
                        let mut rc = [0; 4];
                        GetClientRect(self.hwnd, &mut rc);
                        let (x, y, w, h) = fit(rc[2], rc[3], (ui::W as i32, ui::H as i32));
                        if w > 0 && h > 0 { i.mouse = Some([(at[0] - x) * ui::W as i32 / w, (at[1] - y) * ui::H as i32 / h]); }
                    }
                    self.cursor = at;
                    i.click |= m.msg == 0x201; i.away |= m.msg == 0x204;
                }
                0x20A => if (m.w >> 16) as i16 > 0 { i.up = true } else { i.down = true }, // the wheel
                0x102 => if let Some(c) = char::from_u32(m.w as u32) { if !c.is_control() { i.text.push(c); } },
                _ => {}
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        if cfg.full != self.full { self.set_full(cfg.full); }
        // Keys left as they were follow their place on this keyboard.
        for (k, o) in self.keys.iter_mut().enumerate() { *o = if cfg.keys[k] != 0 { cfg.keys[k] } else { usual(ui::PLACES[k]) }; }
        self.pads = cfg.pad;
        self.pad.dead = ui::DEAD[cfg.dead as usize] as i32 * 32768 / 100;
        self.pad.poll();
        self.filter.mist = cfg.mist;
        (self.kind, self.sync) = (cfg.filter, cfg.sync);
        true
    }

    fn say(&mut self, t: &str) { self.note = (t.into(), 150); }

    unsafe fn front(&self) -> bool { GetForegroundWindow() == self.hwnd }
    /// Buttons of both players and the pause, from the keyboard, the pads and the mouse.
    unsafe fn buttons(&mut self, plug: Plug) -> u32 {
        if !self.front() { return 0; }
        let mut all = 0;
        for k in 0..2 {
            let on = ui::pad_jobs(&self.pads[k]).map(|b| self.pad.raw[k] & b != 0);
            // Two pictures down, two up.
            let auto = self.beat & 2 == 0;
            let own = self.pad.now[k] & 15 | if on[0] || on[3] && auto { A } else { 0 } | if on[1] || on[4] && auto { B } else { 0 };
            all |= (own as u32) << (6 * k) | if on[2] { PAUSE } else { 0 };
        }
        let down = |k: u16| GetAsyncKeyState(k as i32) < 0;
        for (i, &k) in self.keys.iter().enumerate() { if down(k) { all |= 1 << i; } }
        if plug != Plug::Pads { for (key, bit) in [(1, A), (2, B)] { if down(key) { all |= bit as u32; } } }
        // Opposite directions at once crash some games.
        for both in [3, 12, 3 << 6, 12 << 6] { if all & both == both { all &= !both; } }
        all
    }
    /// The gun aims where the mouse is, and the paddle or the ball follows its moves: it stays in the middle of the window meanwhile.
    unsafe fn mouse(&mut self, c: &mut Console) {
        (c.aim, c.moved) = ([-1; 2], [0; 2]);
        if c.kind.plug == Plug::Pads || !self.front() { return; }
        let (mut at, mut rc) = ([0i32; 2], [0; 4]);
        GetCursorPos(&mut at);
        GetClientRect(self.hwnd, &mut rc);
        let mut zero = [0; 2];
        ClientToScreen(self.hwnd, &mut zero);
        let (w, h, left) = { let s = c.source(); (s.w as i32, s.h as i32, s.left as i32) };
        let (x, y, pw, ph) = fit(rc[2], rc[3], (8 * w, 7 * h));
        if pw <= 0 || ph <= 0 { return; }
        if c.kind.plug == Plug::Gun {
            let (mut dx, mut dy) = (at[0] - zero[0] - x, at[1] - zero[1] - y);
            // On the curved glass, the game is not where a flat one has it: as in filter.hlsl.
            if self.kind == crate::filter::CURVED && self.screen.as_ref().is_some_and(|s| s.graphics || self.force) {
                let [u, v] = [(dx, pw), (dy, ph)].map(|(d, n)| d as f32 * 2.0 / n as f32 - 1.0);
                (dx, dy) = (((u * (1.0 + v * v * 0.030) + 1.0) * pw as f32 / 2.0) as i32, ((v * (1.0 + u * u * 0.042) + 1.0) * ph as f32 / 2.0) as i32);
            }
            if (0..pw).contains(&dx) && (0..ph).contains(&dy) { c.aim = [dx * w / pw + left, dy * h / ph]; }
            return;
        }
        let middle = [zero[0] + rc[2] / 2, zero[1] + rc[3] / 2];
        for k in 0..2 { self.hand[k] += (at[k] - middle[k]) as f32 * 256.0 / pw as f32; c.moved[k] = self.hand[k] as i32; self.hand[k] = self.hand[k].fract(); }
        SetCursorPos(middle[0], middle[1]);
    }
    /// The mouse is about to be followed: from the middle, without a jump. A cross for the gun, nothing for what never leaves the middle.
    unsafe fn hold(&mut self, plug: Plug) {
        let cursor = match plug { Plug::Pads => LoadCursorW(null(), 32512 as Ptr), Plug::Gun => LoadCursorW(null(), 32515 as Ptr), _ => null() };
        SetClassLongPtrW(self.hwnd, -12, cursor as isize);
        if matches!(plug, Plug::Paddle | Plug::Ball) && self.front() {
            let (mut rc, mut zero) = ([0; 4], [0; 2]);
            GetClientRect(self.hwnd, &mut rc);
            ClientToScreen(self.hwnd, &mut zero);
            SetCursorPos(zero[0] + rc[2] / 2, zero[1] + rc[3] / 2);
        }
        self.hand = [0.0; 2];
    }

    /// The pad drives the menus too, repeating while a direction is held.
    unsafe fn pad_input(&mut self) {
        let b = if self.front() { self.pad.now[0] | self.pad.now[1] } else { 0 };
        self.repeat = if b != 0 && b == self.held { self.repeat + 1 } else { 0 };
        let new = b & !self.held | if self.repeat > 20 && self.repeat % 4 == 0 { b & (UP | DOWN | LEFT | RIGHT) } else { 0 };
        self.held = b;
        let raw = if self.front() { self.pad.raw[0] | self.pad.raw[1] } else { 0 };
        self.input.pad = Some((raw & !self.held_raw).trailing_zeros() as u8).filter(|&k| k < 12);
        self.held_raw = raw;
        let i = &mut self.input;
        i.ok |= new & (A | START) != 0; i.back |= new & B != 0; i.menu |= new & SELECT != 0; i.page_up |= new & L != 0; i.page_down |= new & R != 0;
        i.up |= new & UP != 0; i.down |= new & DOWN != 0; i.left |= new & LEFT != 0; i.right |= new & RIGHT != 0;
    }

    unsafe fn set_full(&mut self, on: bool) {
        self.full = on;
        if on { self.place = fill(self.hwnd); } else {
            let p = self.place;
            SetWindowLongW(self.hwnd, -16, 0x10CF_0000);
            SetWindowPos(self.hwnd, null(), p[0], p[1], p[2] - p[0], p[3] - p[1], 0x20);
        }
    }

    /// The filter on the graphics card, at the size of the window: false if there is none.
    unsafe fn paint(&mut self, s: &Source, to: (usize, usize)) -> bool {
        let Some(screen) = self.screen.as_mut().filter(|s| s.graphics || self.force) else { return false };
        self.filter.plain(s).is_some_and(|dots| screen.draw(self.kind, dots, (s.w, s.h), to))
    }
    /// The picture as it is shown, and its width.
    unsafe fn shot(&mut self, s: &Source) -> (Vec<u32>, usize) {
        let mut rc = [0; 4];
        GetClientRect(self.hwnd, &mut rc);
        let (_, _, w, h) = fit(rc[2].max(1), rc[3].max(1), shape(s));
        let to = (w.max(1) as usize, h.max(1) as usize);
        let mut dots = vec![];
        if self.paint(s, to) && self.screen.as_mut().is_some_and(|s| s.read(&mut dots)) { return (dots, to.0); }
        let (w, _, dots) = self.filter.apply(self.kind, s, to);
        (dots.to_vec(), w)
    }
    unsafe fn show(&mut self, s: &Source) {
        let mut rc = [0; 4];
        GetClientRect(self.hwnd, &mut rc);
        let (cw, ch) = (rc[2], rc[3]);
        let (x, y, w, h) = fit(cw, ch, shape(s));
        if w <= 0 || h <= 0 { return; }
        let to = (w as usize, h as usize);
        let over = self.note.1 > 0 || self.effect.is_some() || !self.ra.toasts.is_empty();
        // What is laid over the picture is drawn here: then it comes back from the card.
        let mut back = std::mem::take(&mut self.back);
        let card = self.paint(s, to) && (!over || self.screen.as_mut().is_some_and(|s| s.read(&mut back)));
        let (pw, ph, dots) = if card { (to.0, to.1, &mut back[..]) } else { self.filter.apply(self.kind, s, to) };
        if self.note.1 > 0 { self.note.1 -= 1; ui::stamp(dots, pw, &self.note.0); }
        if self.effect.as_mut().is_some_and(|e| !e.draw(dots, pw)) { self.effect = None; }
        if self.ra.toasts.front_mut().is_some_and(|t| !t.draw(dots, pw, &self.art.map)) { self.ra.toasts.pop_front(); }
        // The place of the window may change at any time, and the rate of the screen with it: asked now and then.
        self.beat = self.beat.wrapping_add(1);
        if self.beat % 64 == 1 { self.rate = screen::rate(&monitor(self.hwnd).name); }
        let now = Instant::now();
        if self.free.is_some_and(|t| t < now) { self.free = None; }
        let every = if self.sync && self.free.is_none() { screen::every(self.rate, 1.0 / self.period.as_secs_f64()) } else { 0 };
        if self.again.is_some_and(|t| t < now) { self.screen = screen::Screen::open(self.hwnd); self.again = self.screen.is_none().then(|| now + Duration::from_secs(2)); }
        self.every = 0;
        if let Some(s) = &mut self.screen {
            if s.show((cw, ch), &screen::Shown { place: (x, y, w, h), size: (pw, ph), dots: (over || !card).then_some(&dots[..]) }, every) { self.every = every; } else { (self.screen, self.again) = (None, Some(now)); }
        } else {
            (self.dib.w, self.dib.h) = (pw as i32, -(ph as i32));
            let dc = GetDC(self.hwnd);
            SetStretchBltMode(dc, 3);
            StretchDIBits(dc, x, y, w, h, 0, 0, pw as i32, ph as i32, dots.as_ptr().cast(), &self.dib, 0, 0x00CC_0020);
            for (bx, by, bw, bh) in [(0, 0, x, ch), (x + w, 0, cw - x - w, ch), (0, 0, cw, y), (0, y + h, cw, ch - y - h)] {
                if bw > 0 && bh > 0 { PatBlt(dc, bx, by, bw, bh, 0x42); }
            }
            ReleaseDC(self.hwnd, dc);
        }
        self.late.made(Instant::now());
        if over { self.filter.again(); }
        self.back = back;
    }
    /// Menus stay sharp, whatever the filter of the games.
    unsafe fn menus(&mut self, s: &Screen) { (self.kind, self.period, self.filter.mist) = (0, TICK, false); self.show(&Source { dots: s, stride: ui::PW, sub: 0, left: 0, w: ui::PW, h: ui::PH, scale: &[(1, 1); ui::PH] }); }

    /// The sound of a picture, with the small sounds of the program over it.
    unsafe fn hear(&mut self, pcm: &[[i16; 2]], volume: u8) {
        self.mixer.run(pcm);
        let n = self.voice.len().min(self.mixer.out.len());
        for (o, v) in self.mixer.out.iter_mut().zip(self.voice.drain(..n)) { for k in 0..2 { o[k] = o[k].saturating_add(v[k]); } }
        self.sound.play(&self.mixer.out, volume);
    }
    /// The game is stopped: only the small sounds.
    unsafe fn hush(&mut self, volume: u8) { self.sound.rest(); if !self.voice.is_empty() { self.hear(&[[0; 2]; 829], volume); } }
    /// Until the next picture: when the screen is ready for it, or `period` after the last one.
    fn wait(&mut self, period: Duration) {
        if self.every > 0 {
            if let Some(s) = &self.screen { unsafe { s.wait(); } }
            let now = Instant::now();
            self.late.came((now - self.due).as_secs_f64() / self.period.as_secs_f64(), self.every);
            self.due = now;
            // Not held back: a timer for a while.
            if !self.pace.beat(self.period.as_secs_f64()) { (self.free, self.pace) = (Some(self.due + Duration::from_secs(2)), screen::Pace::new(TICK.as_secs_f64())); }
            return;
        }
        self.due += period;
        match self.due.checked_duration_since(Instant::now()) {
            Some(d) => std::thread::sleep(d),
            None => self.due = Instant::now(),
        }
    }
    /// Then until the last moment to read the buttons, if the screen sets the pace: see `Late`.
    fn linger(&mut self) {
        let held = self.every > 0 && self.free.is_none() && self.screen.as_ref().is_some_and(|s| s.tells());
        if held { std::thread::sleep((self.due + self.late.rest(self.period.as_secs_f64())).saturating_duration_since(Instant::now())); }
        self.late.reads(held);
    }
}
/// The key at a place of the keyboard; beyond 0x100, those of the arrows.
unsafe fn usual(place: u16) -> u16 { match place { 0x148 => 0x26, 0x150 => 0x28, 0x14B => 0x25, 0x14D => 0x27, p => MapVirtualKeyW(p as u32, 1) as u16 } }

/// Time between two pictures of the menus.
const TICK: Duration = Duration::from_nanos(16_688_000);

/// What the player wants of the console.
fn tune(c: &mut Console, cfg: &Config) {
    (c.all, c.fm, c.crop, c.glasses, c.boost) = (cfg.all, cfg.fm, cfg.crop, cfg.glasses, ui::boost()[cfg.boost as usize].1);
    let or = |v: u8, own: bool| if v == 0 { own } else { v == 2 };
    (c.pal, c.japan) = (or(cfg.rate, c.kind.pal), or(cfg.place, c.kind.japan));
}
/// Games only look for these when they start.
fn early(cfg: &Config) -> (bool, u8, u8) { (cfg.fm, cfg.rate, cfg.place) }

/// The middle of the game three times larger, through the filter chosen, and its width.
fn glimpse([alone, through]: &mut [Filter; 2], s: &Source, cfg: &Config) -> Option<(Vec<u32>, usize)> {
    let (w, h) = (170.min(s.w), 128.min(s.h));
    alone.mist = cfg.mist;
    let dots = alone.plain(s)?;
    let part: Vec<u32> = (0..h).flat_map(|y| &dots[(y + (s.h - h) / 2) * s.w + (s.w - w) / 2..][..w]).copied().collect();
    let (wide, _, dots) = through.apply(cfg.filter, &Source { dots: &part, stride: w, sub: w, left: 0, w, h, scale: &[(1, 1); 128] }, (3 * w, 3 * h));
    Some((dots.to_vec(), wide))
}

/// Plays until the user leaves; false if the window was closed.
unsafe fn play(w: &mut Window, cfg: &mut Config, c: &mut Console, e: &Entry, from_launcher: bool, resume: bool) -> bool {
    let id = &e.id();
    // A mod does not start from the save of the game: its own may be beside it.
    let mut battery = Battery::open(c, save_path(id, "sav"), e.patch.as_deref().unwrap_or(e.file()));
    let title = e.mod_name().unwrap_or(e.name.clone());
    if !battery.on { w.say(tr("SAUVEGARDE ILLISIBLE, NON REMPLACEE", "SAVE CANNOT BE READ, NOT REPLACED")); }
    let (mut past, mut count, mut now) = (Rewind::default(), 0u32, vec![]);
    // The place that F5 and F7 use: the last one saved, loaded or chosen.
    let mut slot = latest(id, ui::SLOTS).unwrap_or(0);
    let write = |c: &mut Console, slot: usize| {
        let mut d = c.save();
        let s = c.source();
        for j in 0..SHOT.1 { for i in 0..SHOT.0 { d.extend(&s.small(i, j, SHOT.0, SHOT.1).to_le_bytes()[..3]); } }
        write_whole(&state_path(id, slot), &d)
    };
    let save = |w: &mut Window, c: &mut Console, slot: usize| {
        if write(c, slot).is_err() { return w.say(tr("ETAT NON SAUVE", "STATE NOT SAVED")); }
        w.effect = Some(ui::Effect::saved(slot, w.shot(&c.source())));
        w.voice = ui::chime(true, RATE);
    };
    let load = |w: &mut Window, c: &mut Console, slot: usize| {
        match read_state(id, slot).map(|d| { let before = w.shot(&c.source()); (before, c.load(&d.0)) }) {
            Ok((before, Ok(()))) => {
                // Its picture is only known once it is played: then back to the state.
                let mut now = vec![];
                c.put(&mut now);
                c.play(0, false);
                if slot != LEFT_THERE { w.effect = Some(ui::Effect::loaded(slot, before, w.shot(&c.source()))); }
                c.take(&now);
                w.voice = ui::chime(false, RATE);
                w.ra.book.restart();
            }
            Ok((_, Err(why))) => w.say(why),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => w.say(tr("AUCUN ETAT SAUVE", "NO SAVED STATE")),
            Err(_) => w.say(tr("ETAT ILLISIBLE", "STATE CANNOT BE READ")),
        }
    };
    let mut codes = cheats::read(&String::from_utf8_lossy(&std::fs::read(cheats_path(id)).unwrap_or_default()));
    let on = cheats::pokes(&codes);
    if !on.is_empty() { w.say(&trf!("CODES DE TRICHE ACTIFS: {}", "CHEAT CODES ON: {}", on.len())); }
    c.cheat(on);
    cfg.enter(std::fs::read_to_string(own_path(id)).ok().as_deref());
    tune(c, cfg);
    w.effect = None;
    w.ra.open(cfg, e);
    if resume { load(w, c, latest(id, LEFT_THERE + 1).unwrap_or(slot)); }
    let mut before = early(cfg);
    let mut pause: Option<Pause> = None;
    // For the picture beside the filters: the game alone, then through the filter.
    let mut look: [Filter; 2] = Default::default();
    let mut screen: Box<Screen> = vec![0; ui::PW * ui::PH].into_boxed_slice().try_into().unwrap();
    let (mut tick, mut combo) = (0u32, false);
    // Buttons still down since a menu: not for the game until they are released.
    let mut stale = u32::MAX;
    w.hold(c.kind.plug);
    w.due = Instant::now();
    crash::playing(Some((id, c)));
    let open = loop {
        if !w.poll(cfg) { break false; }
        tick = tick.wrapping_add(1);
        // Every five seconds.
        if tick % 300 == 0 && !battery.keep(c) { w.say(tr("SAUVEGARDE IMPOSSIBLE", "CANNOT SAVE")); }
        if let Some(t) = w.ra.poll(cfg, Some(e)) { w.say(&t); }
        // Pictures of the achievements just won, or being read.
        let mut wanted: Vec<String> = w.ra.toasts.iter().map(|t| t.badge.clone()).collect();
        if let Some(p) = &pause { wanted.extend(p.wanted(&w.ra.book)); }
        w.art.poll(wanted);
        if let Some(p) = &mut pause {
            stale = u32::MAX;
            w.pad_input();
            let choice = p.update(&w.input, cfg, &w.ra.book);
            if p.cheats != codes {
                codes = p.cheats.clone();
                c.cheat(cheats::pokes(&codes));
                if write_whole(&cheats_path(id), cheats::write(&codes).as_bytes()).is_err() { w.say(tr("CODES NON ENREGISTRES", "CODES NOT SAVED")); }
            }
            let wide = fit(ui::W as i32, ui::H as i32, shape(&c.source())).2 as usize;
            screen.fill(0);
            ui::picture(&mut screen, &c.source(), ((ui::W - wide) / 2, 0, wide, ui::H), true);
            let view = if p.looks() { glimpse(&mut look, &c.source(), cfg) } else { None };
            p.draw(&mut screen, cfg, &title, (8 * SHOT.0, 7 * SHOT.1), (&w.ra.book, &w.art.map), tick, view.as_ref());
            w.menus(&screen);
            w.hush(cfg.volume);
            w.wait(TICK);
            (w.kind, w.filter.mist) = (cfg.filter, cfg.mist);
            match choice {
                Choice::Stay => {}
                Choice::Resume => pause = None,
                Choice::Save(k) => { slot = k; save(w, c, k); pause = None; }
                Choice::Load(k) => { slot = k; load(w, c, k); pause = None; }
                Choice::Reset => { count = 0; before = early(cfg); tune(c, cfg); c.reset(); w.ra.book.restart(); pause = None; }
                Choice::Quit => break true,
            }
            tune(c, cfg);
            if pause.is_none() {
                if w.test.is_none() { write_both(cfg, id); }
                w.hold(c.kind.plug);
                if before != early(cfg) { before = early(cfg); if count > 0 { w.say(tr("RECOMMENCER LE JEU POUR CE REGLAGE", "RESTART THE GAME FOR THIS SETTING")); } }
            }
            continue;
        }
        // Keys the game uses are left to it.
        let used = w.keys;
        let free = |k: u16| !used.contains(&k);
        match w.input.key { Some(0x74) if free(0x74) => save(w, c, slot), Some(0x76) if free(0x76) => load(w, c, slot), _ => {} }
        if w.effect.as_ref().is_some_and(|e| e.holds()) {
            w.show(&c.source());
            w.hush(cfg.volume);
            w.wait(TICK);
            continue;
        }
        let b = w.buttons(c.kind.plug);
        w.mouse(c);
        stale &= b;
        // Backspace or the left trigger goes back in time, Tab or the right one runs faster.
        let front = w.front();
        let held = |k: u16, pull: bool| front && (pull || free(k) && GetAsyncKeyState(k as i32) < 0);
        let (back, fast) = (held(0x08, ui::unused(&w.pads, &w.pad.raw, 6)), held(0x09, ui::unused(&w.pads, &w.pad.raw, 7)));
        // F1, Escape, or Select and Start together on the pad.
        let both = w.pad.now.iter().any(|p| p & (SELECT | START) == SELECT | START);
        if w.input.toggle || w.input.back || both && !combo { w.held = w.pad.now[0] | w.pad.now[1]; w.hold(Plug::Pads); w.effect = None; pause = Some(Pause::new(from_launcher, slots(id), slot, codes.clone())); }
        combo = both;
        let keys = b & !stale;
        // Three times faster than it was played.
        if back { if tick % 2 == 0 { past.back(c); w.ra.book.restart(); } w.note = ("<<".into(), 2); } else if fast { w.note = (">>".into(), 2); }
        let times = if fast && !back { ui::FAST[cfg.fast as usize] } else { 1 };
        // Playing ahead would show what a rewind just left.
        let ahead = if fast || back { 0 } else { cfg.ahead };
        for k in 1..=times {
            c.play(keys, k < times || ahead > 0);
            c.moved = [0; 2];
            count += 1;
            // Going back plays again what was played: nothing to win there.
            if back { continue; }
            if w.ra.frame(c, cfg) { w.voice = ui::chime(true, RATE); write_config(cfg); }
            if count % Rewind::EVERY == 0 { past.push(c); }
        }
        w.period = if w.fake && w.rate > 0 { Duration::from_secs_f64(1.0 / w.rate as f64) } else { period(c) };
        if !fast && !back { w.mixer.step = if w.every > 0 { Mixer::paced(c.pal, w.period.as_secs_f64(), w.pace.real, w.sound.ahead()) } else { Mixer::step(c.pal) }; w.hear(&c.pcm, cfg.volume); } else { w.sound.rest(); }
        // The game answers some pictures late: that much is played ahead, shown, then taken back.
        if ahead > 0 {
            c.put(&mut now);
            for k in 1..=ahead { c.play(keys, k < ahead); }
        }
        w.show(&c.source());
        if ahead > 0 { c.take(&now); }
        // The sound card has its own clock: follow it, so that its queue never runs dry nor overflows.
        w.wait(if fast { w.period } else { w.period.mul_f64(1.0 + 0.005 * w.sound.ahead().clamp(-1.0, 1.0)) });
        if !fast { w.linger(); }
    };
    crash::playing(None);
    // Ten seconds at least: a glance at a game does not replace where it was left.
    if (count > 600 || resume) && w.test.is_none() { let _ = write(c, LEFT_THERE); }
    w.hold(Plug::Pads);
    w.effect = None;
    w.voice.clear();
    w.ra.close();
    // The second call waits for the first, and tries again if it failed.
    battery.keep(c);
    if !battery.keep(c) && !battery.keep(c) { eprintln!("Sauvegarde impossible ({})", battery.path.display()); }
    if w.test.is_none() { write_both(cfg, id); }
    cfg.leave();
    open
}

/// A game given by its path, or dropped on the program: played at once.
pub fn direct(path: &Path) {
    if let Err(why) = start(&std::path::absolute(path).unwrap_or(path.into())) {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        unsafe { MessageBoxW(null(), wide(&why).as_ptr(), wide("SEGAMARK3NATIVE").as_ptr(), 0x30); }
    }
}
fn start(path: &Path) -> Result<(), String> {
    let mut cfg = read_config();
    if !path.exists() { return Err(trf!("FICHIER ABSENT\n{}", "FILE NOT FOUND\n{}", path.display())); }
    let kind = path.extension().unwrap_or_default().to_string_lossy().to_uppercase();
    let e = if path.is_file() && kind != "ZIP" {
        Entry { name: path.file_stem().unwrap_or_default().to_string_lossy().into(), kind: 0, place: Place::File(path.into()), patch: None }
    } else {
        let mut l = Library::scan(path);
        // A folder, or several games: to be chosen.
        if path.is_dir() || l.games.len() > 1 { launcher(Some(path)); return Ok(()); }
        l.games.pop().ok_or(tr("AUCUN JEU ICI", "NO GAMES HERE"))?
    };
    let mut c = e.open()?;
    unsafe {
        let mut w = Window::open(&e.name, true);
        cfg.full = true;
        play(&mut w, &mut cfg, &mut c, &e, false, false);
        DestroyWindow(w.hwnd);
    }
    Ok(())
}

/// --window <game> <pictures> [filter] [sync] [card]: as it is played, on the screen; then how regular the pictures were. `fake`: at the rate of the screen, to try the synchronisation anywhere; `force`: the filters of the graphics card without one.
pub fn measure(path: &Path, n: u32, filter: u8, fake: bool, force: bool) {
    let e = Entry { name: path.file_stem().unwrap_or_default().to_string_lossy().into(), kind: 0, place: Place::File(path.into()), patch: None };
    let (mut cfg, mut c) = (read_config(), match e.open() { Ok(c) => c, Err(why) => return println!("REFUSE {why}") });
    unsafe {
        let mut w = Window::open(&e.name, true);
        (w.test, w.fake, w.force, cfg.filter) = (Some((n, vec![])), fake, force, filter.min(crate::filter::names().len() as u8 - 1));
        play(&mut w, &mut cfg, &mut c, &e, false, false);
        // The first second starts everything.
        let all: Vec<f64> = w.test.take().map_or(vec![], |t| t.1).windows(2).skip(60).map(|t| (t[1] - t[0]).as_secs_f64() * 1000.0).collect();
        let (own, mean) = (period(&c).as_secs_f64() * 1000.0, all.iter().sum::<f64>() / all.len().max(1) as f64);
        let off = |by: f64| all.iter().filter(|t| (*t - mean).abs() > by).count();
        println!("image={} ecran={} par_image={} jeu={own:.2} moyenne={mean:.2} pire={:.2} ecarts_1ms={} ecarts_5ms={} sur={} son={} avance_son={:.1} touches_ecran={:.1}", match &w.screen { Some(s) if s.graphics => "direct3d", Some(_) => "direct3d_processeur", None => "gdi" }, w.rate, w.every, all.iter().fold(0.0, |a, &b| b.max(a)), off(1.0), off(5.0), all.len(), match (&w.sound.short, &w.sound.wave) { (Some(_), _) => "court", (_, Some(_)) => "ancien", _ => "aucun" }, w.sound.ahead(), w.late.sum.0 * 1000.0 / w.late.sum.1.max(1) as f64);
        DestroyWindow(w.hwnd);
    }
}

/// `dir`: a folder or an archive to look into, instead of the usual one.
pub fn launcher(dir: Option<&Path>) {
    let mut cfg = read_config();
    if let Some(d) = dir { cfg.dir = std::path::absolute(d).unwrap_or(d.into()); }
    let games = |dir: &Path| if dir.as_os_str().is_empty() { vec![] } else { Library::scan(dir).games.into_iter().map(|entry| Game { entry, state: false }).collect::<Vec<_>>() };
    let list = games(&cfg.dir);
    let mut l = Launcher::new(cfg, list);
    l.mods = config_path().with_file_name("mods");
    if crash::news() { l.status = trf!("LE PROGRAMME S'EST ARRETE LA DERNIERE FOIS. RAPPORT: {}", "THE PROGRAM CRASHED LAST TIME. REPORT: {}", crash::path().display()); }
    // Where the last question to GameBanana is answered: older ones no longer matter.
    let mut web: Option<Receiver<Result<mods::Page, String>>> = None;
    unsafe {
        let mut w = Window::open("SEGAMARK3NATIVE", l.cfg.full);
        let mut screen: Box<Screen> = vec![0; ui::PW * ui::PH].into_boxed_slice().try_into().unwrap();
        let mut preview: Option<(Entry, Result<Console, String>)> = None;
        let mut resumed = false;
        while w.poll(&mut l.cfg) {
            w.pad_input();
            if w.ra.poll(&mut l.cfg, None).is_some() || l.cfg.said == tr("CONNECTE", "CONNECTED") { l.cfg.said = tr("CONNEXION REUSSIE", "CONNECTED TO THE ACCOUNT").into(); write_config(&l.cfg); }
            let input = std::mem::take(&mut w.input);
            match l.update(&input) {
                Order::Nothing => {}
                Order::Quit => break,
                Order::Ask(e, ask) => {
                    let ((to, from), dir) = (channel(), l.mods.clone());
                    std::thread::spawn(move || { let _ = to.send(mods::answer(&e, &dir, ask, &net::mods)); });
                    web = Some(from);
                }
                Order::Rescan => { l.games = games(&l.cfg.dir); l.filter(); l.status.clear(); write_config(&l.cfg); }
                Order::Play(e, resume) => {
                    preview = None;
                    write_config(&l.cfg);
                    match e.open() {
                        Ok(mut c) => { l.status.clear(); l.cfg.full = true; if !play(&mut w, &mut l.cfg, &mut c, &e, true, resume) { break; } }
                        Err(why) => l.status = why.replace('\n', " "),
                    }
                    w.due = Instant::now();
                    l.filter();
                }
            }
            if let Some(Ok(r)) = web.as_ref().map(|w| w.try_recv()) { web = None; l.found(r); }
            if l.still % 30 == 0 { if let Some(g) = l.selected_mut() { g.state = latest(&g.entry.id(), LEFT_THERE + 1).is_some(); } }
            // Half a second on the same game starts its preview.
            let chosen = l.selected().map(|g| &g.entry);
            if preview.as_ref().map(|p| &p.0) != chosen { preview = None; }
            if let (None, Some(e), true) = (&preview, chosen, l.still > 30) {
                let mut c = e.open();
                if let Ok(c) = &mut c { tune(c, &l.cfg); }
                // Where the player left, if there is a state.
                resumed = c.as_mut().is_ok_and(|c| latest(&e.id(), LEFT_THERE + 1).is_some_and(|k| read_state(&e.id(), k).is_ok_and(|d| c.load(&d.0).is_ok())));
                preview = Some((e.clone(), c));
            }
            let tick = l.still;
            let shown = match &mut preview {
                Some((_, Ok(c))) => { c.play(if tick % 128 < 4 && tick > 200 && !resumed { A as u32 } else { 0 }, false); Ok(c.source()) }
                Some((_, Err(why))) => Err(why.as_str()),
                None => Err("..."),
            };
            w.art.poll(l.wanted());
            l.draw(&mut screen, shown.as_ref().map_err(|e| *e), &w.art.map);
            w.menus(&screen);
            w.wait(TICK);
        }
        write_config(&l.cfg);
        DestroyWindow(w.hwnd);
    }
}

#[test]
fn sound_keeps_its_length_and_level() {
    let mut m = Mixer::new();
    let mut n = 0;
    for _ in 0..64 { m.run(&[[1000, -1000]; 1024]); n += m.out.len(); assert!(m.out.iter().all(|s| (999..=1000).contains(&s[0]) && s[1] == -s[0])); }
    assert!((63273..=63275).contains(&n), "{n}");
}
