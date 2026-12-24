//! Launcher, pause menu, saved states, achievements and settings.
//! Nothing here depends on Windows, so that every screen can be drawn and tested anywhere.
use crate::lang::{self, tr, trf};
use crate::{cheats::{self, Cheat}, filter::{blend, share, Source, names}, mods::{self, Ask, Page as Mods, Pick}, ra::Book, zip::Entry};
use std::{collections::HashMap, path::{Path, PathBuf}};

pub const W: usize = 640;
pub const H: usize = 360;
/// Places are given on 640 x 360 points, each drawn with 2 x 2 dots: covers need the detail.
pub const DOTS: usize = 2;
pub const PW: usize = W * DOTS;
pub const PH: usize = H * DOTS;
pub type Screen = [u32; PW * PH];
const D: i32 = DOTS as i32;

const BLACK: u32 = 0x08090D;
const WHITE: u32 = 0xFFFFFF;
const PANEL: u32 = 0x1D202B;
const EDGE: u32 = 0x3A4056;
const PALE: u32 = 0xC8CCDC;
const GREY: u32 = 0x868CA0;
const GOLD: u32 = 0xF2C14E;
/// The red of the console.
const COLOR: u32 = 0xE8413C;
/// One for each place of a saved state.
pub const SLOTS: usize = 6;
const CARD: [u32; SLOTS] = [0xE0488C, 0xF2C14E, 0x9BBC0F, 0x35B8C8, 0x7C78E8, 0xF07A3C];

const ARROW: u8 = 96;
const STAR: u8 = 97;
/// Drawings of the lines of the pause menu, in their order.
const ICONS: [u8; 8] = [ARROW, 99, 100, 101, 102, 103, 104, 105];
#[rustfmt::skip]
static FONT: [u64; 74] = [
    0,0x183C3C1818001800,0x6C6C480000000000,0x6CFE6C6CFE6C0000,0x107CD07C16FC1000,0xC6CC183066C60000,0x386C3876DCCC7600,0x1818300000000000,
    0x0C18303030180C00,0x30180C0C0C183000,0x00663CFF3C660000,0x0018187E18180000,0x0000000000181830,0x0000007E00000000,0x0000000000181800,0x060C183060C08000,
    0x384CC6C6C6643800,0x1838181818187E00,0x7CC60E3C78E0FE00,0x7E0C183C06C67C00,0x1C3C6CCCFE0C0C00,0xFCC0FC0606C67C00,0x3C60C0FCC6C67C00,0xFEC60C1830303000,
    0x7CC6C67CC6C67C00,0x7CC6C67E060C7800,0x0018180018180000,0x0018180018183000,0x0C18306030180C00,0x00007E007E000000,0x6030180C18306000,0x7CC60C1818001800,
    0x7CC6DEDEDEC07C00,0x386CC6C6FEC6C600,0xFCC6C6FCC6C6FC00,0x3C66C0C0C0663C00,0xF8CCC6C6C6CCF800,0xFEC0C0FCC0C0FE00,0xFEC0C0FCC0C0C000,0x3E60C0CEC6663E00,
    0xC6C6C6FEC6C6C600,0x7E18181818187E00,0x1E060606C6C67C00,0xC6CCD8F0F8DCCE00,0x6060606060607E00,0xC6EEFEFED6C6C600,0xC6E6F6FEDECEC600,0x7CC6C6C6C6C67C00,
    0xFCC6C6C6FCC0C000,0x7CC6C6C6DECC7A00,0xFCC6C6CEF8DCCE00,0x78CCC07C06C67C00,0x7E18181818181800,0xC6C6C6C6C6C67C00,0xC6C6C6EE7C381000,0xC6C6D6FEFEEEC600,
    0xC6EE7C387CEEC600,0x6666663C18181800,0xFE0E1C3870E0FE00,0x3C30303030303C00,0xC06030180C060200,0x3C0C0C0C0C0C3C00,0x10386CC600000000,0x00000000000000FE,
    0x4060707870604000,0x1038FE7C386C4400,0x02060CD870200000,
    0x18187E3C1800FF00,0x183C7E181800FF00,0x7EBDBD7E3C183C00,0x0024428142240000,0x5A7EE742E77E5A00,0x3D43478080423C00,0x00C66C38386CC600,
];

/// In a picture `wide` dots wide.
fn fill(s: &mut [u32], wide: usize, x: i32, y: i32, w: i32, h: i32, c: u32) {
    let (from, to) = (x.clamp(0, wide as i32) as usize, (x + w).clamp(0, wide as i32) as usize);
    if from < to { for row in s.chunks_exact_mut(wide).take((y + h).max(0) as usize).skip(y.max(0) as usize) { row[from..to].fill(c); } }
}
fn rect(s: &mut Screen, x: i32, y: i32, w: i32, h: i32, c: u32) { fill(s, PW, x * D, y * D, w * D, h * D, c); }
fn letter(s: &mut [u32], wide: usize, x: i32, y: i32, g: u8, c: u32, size: i32) {
    let bits = FONT[(g as usize).wrapping_sub(32).min(FONT.len() - 1)];
    for k in 0..64 { if bits >> (63 - k) & 1 != 0 { fill(s, wide, x + k % 8 * size, y + k / 8 * size, size, size, c); } }
}
fn glyph(s: &mut Screen, x: i32, y: i32, g: u8, c: u32, size: i32) { letter(s, PW, x * D, y * D, g, c, size * D); }
/// A picture `from`, `fw` dots wide, at any size and place: the same dots when the size is the same.
fn paste(s: &mut [u32], wide: usize, [x, y, w, h]: [i32; 4], from: &[u32], fw: usize) {
    if w <= 0 || h <= 0 || fw == 0 || from.len() < fw { return; }
    let fh = from.len() / fw;
    // Two points for each dot, both ways: smooth enough when it shrinks.
    let two = |k: i32, n: i32, of: usize| [1, 3].map(|q| (k as usize * 4 + q) * of / (n as usize * 4));
    let columns: Vec<[usize; 2]> = (x.max(0)..(x + w).min(wide as i32)).map(|i| two(i - x, w, fw)).collect();
    let half = |a: u32, b: u32| (a & b) + ((a ^ b) >> 1 & 0x7F7F7F);
    let (top, end) = (y.max(0) as usize, (y + h).clamp(0, (s.len() / wide) as i32) as usize);
    if top >= end || columns.is_empty() { return; }
    share(&mut s[top * wide..end * wide], wide, |first, part| for (j, row) in part.chunks_exact_mut(wide).enumerate() {
        let [a, b] = two((top + first + j) as i32 - y, h, fh).map(|r| &from[r * fw..][..fw]);
        let row = &mut row[x.max(0) as usize..];
        if x == 0 && w as usize == fw && std::ptr::eq(a, b) { row[..fw].copy_from_slice(a); continue; }
        for (o, &[l, r]) in row.iter_mut().zip(&columns) { *o = half(half(a[l], a[r]), half(b[l], b[r])); }
    });
}
crate::filter::wide! { fn tint(dots: &mut [u32], c: u32, n: u32) { for d in dots.iter_mut() { *d = blend(*d, c, n); } } }
/// `n` 256ths of black over a part of the screen, in dots.
fn shade(s: &mut Screen, [x, y, w, h]: [i32; 4], n: u32) {
    if n == 0 { return; }
    let (from, to) = (x.clamp(0, PW as i32) as usize, (x + w).clamp(0, PW as i32) as usize);
    for row in s.chunks_exact_mut(PW).take((y + h).max(0) as usize).skip(y.max(0) as usize) { tint(&mut row[from..to.max(from)], BLACK, n); }
}
/// Upper case without accents, like most cartridges.
fn fold(c: char) -> u8 {
    match c {
        'à' | 'â' | 'ä' | 'À' | 'Â' => b'A', 'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' => b'E', 'î' | 'ï' => b'I',
        'ô' | 'ö' | 'ō' => b'O', 'ù' | 'û' | 'ü' | 'ū' => b'U', 'ç' | 'Ç' => b'C', '’' | '`' => b'\'', '~' | '–' => b'-',
        ' '..='z' => c.to_ascii_uppercase() as u8, _ => b'?',
    }
}
fn text(s: &mut Screen, x: i32, y: i32, t: &str, c: u32) { for (i, ch) in t.chars().enumerate() { glyph(s, x + i as i32 * 8, y, fold(ch), c, 1); } }
/// At most `n` characters; a selected line that is too long slides.
fn fitted(t: &str, n: usize, slide: Option<u32>) -> String {
    let len = t.chars().count();
    if len <= n { return t.into(); }
    let Some(tick) = slide else { return t.chars().take(n - 1).chain(['.']).collect() };
    let turn = len - n + 8;
    t.chars().skip((tick as usize / 10 % turn).saturating_sub(4).min(len - n)).take(n).collect()
}

/// Rounded corners.
fn round(s: &mut Screen, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) { curved(s, [x, y, w, h].map(|v| v * D), r * D, c); }
/// The same, placed on the dots.
fn curved(s: &mut Screen, [x, y, w, h]: [i32; 4], r: i32, c: u32) {
    for j in 0..h {
        // How far the line starts from the side, in the corners.
        let d = (r - 1 - j).max(j - (h - r)).max(0);
        let cut = if d == 0 { 0 } else { r - ((r * r - d * d).max(0) as f32).sqrt().round() as i32 };
        fill(s, PW, x + cut, y + j, w - 2 * cut, 1, c);
    }
}
fn panel(s: &mut Screen, x: i32, y: i32, w: i32, h: i32, edge: u32) { round(s, x, y, w, h, 6, edge); round(s, x + 1, y + 1, w - 2, h - 2, 5, PANEL); }
fn middle(s: &mut Screen, x: i32, y: i32, t: &str, c: u32) { text(s, x - t.chars().count() as i32 * 4, y, t, c); }

#[derive(Default, Clone)]
pub struct Input {
    pub up: bool, pub down: bool, pub left: bool, pub right: bool, pub ok: bool, pub back: bool, pub menu: bool,
    pub page_up: bool, pub page_down: bool, pub erase: bool,
    pub text: String,
    /// Last key pressed, as a Windows virtual key; last button of a pad, by its number in `PAD`.
    pub key: Option<u16>, pub pad: Option<u8>,
    /// F1: opens the menu, or leaves it from wherever it is.
    pub toggle: bool,
    /// Where the mouse went, on the points of the screen; its left button, then its right one.
    pub mouse: Option<[i32; 2]>, pub click: bool, pub away: bool,
}
impl Input {
    fn over(&self, [x, y, w, h]: [i32; 4]) -> bool { self.mouse.is_some_and(|m| (x..x + w).contains(&m[0]) && (y..y + h).contains(&m[1])) }
}

/// Buttons in the order of the console, from the lowest bit up.
pub fn buttons() -> [&'static str; 13] { [tr("J1 HAUT", "P1 UP"), tr("J1 BAS", "P1 DOWN"), tr("J1 GAUCHE", "P1 LEFT"), tr("J1 DROITE", "P1 RIGHT"), tr("J1 BOUTON 1", "P1 BUTTON 1"), tr("J1 BOUTON 2", "P1 BUTTON 2"), tr("J2 HAUT", "P2 UP"), tr("J2 BAS", "P2 DOWN"), tr("J2 GAUCHE", "P2 LEFT"), tr("J2 DROITE", "P2 RIGHT"), tr("J2 BOUTON 1", "P2 BUTTON 1"), tr("J2 BOUTON 2", "P2 BUTTON 2"), "PAUSE"] }
const N: usize = 13;
pub type Keys = [u16; N];
/// Places on the keyboard, whatever is printed on the keys.
pub const PLACES: Keys = [0x148, 0x150, 0x14B, 0x14D, 0x2C, 0x2D, 0x17, 0x25, 0x24, 0x26, 0x22, 0x23, 0x1C];

/// Buttons of a pad: named as on those of Xbox, then by the numbers of the others.
pub const PAD: [&str; 12] = ["A (1)", "B (2)", "X (3)", "Y (4)", "LB (5)", "RB (6)", "LT (7)", "RT (8)", "BACK (9)", "START (10)", "LS (11)", "RS (12)"];
/// What a player gives a button to: both buttons, the pause, both buttons again and again. 0: as usual, otherwise a number in `PAD` and one.
pub const JOBS: usize = 5;
fn jobs() -> [&'static str; JOBS] { [tr("BOUTON 1", "BUTTON 1"), tr("BOUTON 2", "BUTTON 2"), "PAUSE", tr("BOUTON 1 AUTO", "BUTTON 1 AUTO"), tr("BOUTON 2 AUTO", "BUTTON 2 AUTO")] }
const USUAL: [&str; JOBS] = ["A X", "B Y", "START", "-", "-"];
pub type PadKeys = [[u8; JOBS]; 2];
/// Buttons of a pad that do each job. One that was given a job has no other.
pub fn pad_jobs(own: &[u8; JOBS]) -> [u16; JOBS] {
    let taken = own.iter().filter(|&&b| b != 0).fold(0u16, |t, &b| t | 1 << (b - 1));
    std::array::from_fn(|k| if own[k] != 0 { 1 << (own[k] - 1) } else { [0b0101, 0b1010, 1 << 9, 0, 0][k] & !taken })
}
/// Whether a pad has its button `k` of `PAD` down that its own player gave to nothing.
pub fn unused(own: &PadKeys, raw: &[u16; 2], k: u8) -> bool { (0..2).any(|p| raw[p] >> k & 1 != 0 && !own[p].contains(&(k + 1))) }
/// How far a stick goes before it counts, in hundredths.
pub const DEAD: [u8; 5] = [15, 25, 37, 50, 65];

fn key_name(k: u16) -> String {
    match k {
        0x30..=0x39 | 0x41..=0x5A => (k as u8 as char).to_string(),
        0x60..=0x69 => trf!("PAVE {}", "NUMPAD {}", k - 0x60), 0x70..=0x7B => format!("F{}", k - 0x6F),
        0 => tr("D'ORIGINE", "DEFAULT").into(), 0x0D => tr("ENTREE", "ENTER").into(), 0x10 => tr("MAJ", "SHIFT").into(), 0x11 => "CTRL".into(), 0x12 => "ALT".into(), 0x20 => tr("ESPACE", "SPACE").into(), 0x09 => "TAB".into(), 0x08 => tr("RETOUR", "BACKSPACE").into(),
        0x25 => tr("GAUCHE", "LEFT").into(), 0x26 => tr("HAUT", "UP").into(), 0x27 => tr("DROITE", "RIGHT").into(), 0x28 => tr("BAS", "DOWN").into(),
        _ => trf!("TOUCHE {k}", "KEY {k}"),
    }
}

/// The usual keys on the keyboard of this PC, once known: letters move from one country to another.
pub static USUAL_KEYS: std::sync::OnceLock<Keys> = std::sync::OnceLock::new();
/// The key of a button, by its number in `buttons`.
fn own_key(c: &Config, b: usize) -> String { key_name(if c.keys[b] != 0 { c.keys[b] } else { USUAL_KEYS.get().map_or(0, |k| k[b]) }) }

/// Choices of the settings: what they say, and what they do.
pub fn ahead() -> [&'static str; 4] { [tr("D'ORIGINE", "DEFAULT"), tr("1 IMAGE PLUS TOT", "1 FRAME EARLIER"), tr("2 IMAGES PLUS TOT", "2 FRAMES EARLIER"), tr("3 IMAGES PLUS TOT", "3 FRAMES EARLIER")] }
pub const FAST: [u32; 3] = [2, 4, 8];
/// Games with glasses show each eye in turn.
pub fn glasses() -> [&'static str; 3] { [tr("LES DEUX YEUX", "BOTH EYES"), tr("ROUGE ET CYAN", "RED AND CYAN"), tr("SANS LUNETTES", "NO GLASSES")] }
/// Lines added for the processor, out of 262: the slowdowns of the games go.
pub fn boost() -> [(&'static str, u32); 3] { [(tr("D'ORIGINE", "DEFAULT"), 0), ("+50 %", 131), ("X2", 262)] }
pub fn rate() -> [&'static str; 3] { [tr("SELON LE JEU", "BY GAME"), tr("60 (AMERIQUE)", "60 (AMERICA)"), "50 (EUROPE)"] }
pub fn place() -> [&'static str; 3] { [tr("SELON LE JEU", "BY GAME"), "MASTER SYSTEM", tr("MARK III (JAPON)", "MARK III (JAPAN)")] }

/// An achievement won that the server does not know yet: player, number, hash of the game, and when.
#[derive(Clone, PartialEq)]
pub struct Waiting { pub user: String, pub id: u32, pub hash: String, pub when: u64 }

#[derive(Clone, PartialEq)]
pub struct Config {
    pub dir: PathBuf, pub full: bool,
    /// Numbers in `filter::NAMES`, `AHEAD`, `FAST`, `GLASSES`, `BOOST`, `RATE`, `PLACE`.
    pub filter: u8, pub ahead: u8, pub fast: u8, pub glasses: u8, pub boost: u8, pub rate: u8, pub place: u8,
    /// More than 8 sprites on a line, FM chip, left edge hidden while it scrolls.
    pub all: bool, pub fm: bool, pub crop: bool,
    /// Pictures in step with the screen.
    pub sync: bool,
    /// Texts in English, or in French.
    pub english: bool,
    /// Covers of the games, from the Internet.
    pub covers: bool,
    /// 0 to 10.
    pub volume: u8,
    /// 0 for the usual one.
    pub keys: Keys, pub pad: PadKeys, /** Number in `DEAD`. */ pub dead: u8,
    /// Dots laid one in two are melted into a true mist.
    pub mist: bool,
    /// In a game: whether it has settings of its own; then those of the others. Never written.
    pub own: Option<bool>, usual: String,
    pub favorites: Vec<String>, pub recents: Vec<String>,
    /// RetroAchievements: the token stands for the password, which is never kept.
    pub user: String, pub token: String, pub waiting: Vec<Waiting>,
    /// Not written: name and password to try, and what the server said.
    pub ask: Option<(String, String)>, pub said: String,
}
impl Default for Config {
    fn default() -> Config {
        Config { dir: PathBuf::new(), full: true, filter: 0, ahead: 0, fast: 1, glasses: 2, boost: 0, rate: 0, place: 0, all: true, fm: true, crop: false, sync: true, english: lang::usual(), covers: true, volume: 10, keys: [0; N], pad: [[0; JOBS]; 2], dead: 2, mist: false, own: None, usual: String::new(), favorites: vec![], recents: vec![],
            user: String::new(), token: String::new(), waiting: vec![], ask: None, said: String::new() }
    }
}
impl Config {
    pub fn read(t: &str) -> Config { let mut c = Config::default(); c.take(t); c }
    /// What `t` says; the rest stays.
    pub fn take(&mut self, t: &str) {
        let c = self;
        for (k, v) in t.lines().filter_map(|l| l.split_once('=')) {
            let below = |n: usize, or: u8| v.parse().ok().filter(|&f: &u8| (f as usize) < n).unwrap_or(or);
            match k {
                "dossier" => c.dir = v.into(),
                "plein_ecran" => c.full = v == "1",
                "filtre" => c.filter = below(names().len(), 0),
                "lunettes" => c.glasses = below(glasses().len(), 2),
                "processeur" => c.boost = below(boost().len(), 0),
                "cadence" => c.rate = below(rate().len(), 0),
                "console" => c.place = below(place().len(), 0),
                "avance" => c.ahead = below(ahead().len(), 0),
                "rapide" => c.fast = below(FAST.len(), 1),
                "sprites" => c.all = v == "1",
                "fm" => c.fm = v == "1",
                "bord" => c.crop = v == "1",
                "synchro" => c.sync = v == "1",
                "langue" => c.english = v == "en",
                "jaquettes" => c.covers = v == "1",
                "volume" => c.volume = below(11, 10),
                "touches" => { let list: Vec<u16> = v.split(' ').filter_map(|k| k.parse().ok()).collect(); if let Ok(list) = list.try_into() { c.keys = list; } }
                "favori" => c.favorites.push(v.into()),
                "recent" => c.recents.push(v.into()),
                "compte" => c.user = v.into(),
                "jeton" => c.token = v.into(),
                "attente" => if let [user, id, hash, when] = v.split(' ').collect::<Vec<_>>()[..] {
                    if let (Ok(id), Ok(when)) = (id.parse(), when.parse()) { c.waiting.push(Waiting { user: user.into(), id, hash: hash.into(), when }); }
                },
                "manette" => { let l: Vec<u8> = v.split(' ').filter_map(|b| b.parse().ok()).filter(|&b| b as usize <= PAD.len()).collect(); if l.len() == 2 * JOBS { for (k, b) in l.into_iter().enumerate() { c.pad[k / JOBS][k % JOBS] = b; } } }
                "stick" => c.dead = below(DEAD.len(), 2),
                "trames" => c.mist = v == "1",
                _ => {}
            }
        }
    }
    /// What a game may have of its own.
    pub fn game(&self) -> String {
        let on = |b: bool| b as u8;
        format!("filtre={}\navance={}\nlunettes={}\nprocesseur={}\ncadence={}\nconsole={}\nsprites={}\nfm={}\nbord={}\ntrames={}\ntouches={}\nmanette={}\nstick={}\n", self.filter, self.ahead, self.glasses, self.boost, self.rate, self.place, on(self.all), on(self.fm), on(self.crop), on(self.mist),
            self.keys.map(|k| k.to_string()).join(" "), self.pad.as_flattened().iter().map(|b| b.to_string()).collect::<Vec<_>>().join(" "), self.dead)
    }
    /// A game starts; `own`: its settings, if it has some.
    pub fn enter(&mut self, own: Option<&str>) { self.own = Some(own.is_some()); if let Some(t) = own { self.usual = self.game(); self.take(t); } }
    /// It ends: the settings of the others come back.
    pub fn leave(&mut self) { if self.own.take() == Some(true) { let t = std::mem::take(&mut self.usual); self.take(&t); } }
    fn part(&mut self) { if self.own == Some(true) { self.leave(); self.own = Some(false); } else { self.usual = self.game(); self.own = Some(true); } }
    pub fn write(&self) -> String {
        let own = if self.own == Some(true) { self.usual.clone() } else { self.game() };
        let mut t = format!("dossier={}\nplein_ecran={}\n{own}rapide={}\nsynchro={}\njaquettes={}\nvolume={}\nlangue={}\ncompte={}\njeton={}\n", self.dir.display(), self.full as u8, self.fast, self.sync as u8, self.covers as u8, self.volume, if self.english { "en" } else { "fr" }, self.user, self.token);
        for f in &self.favorites { t += &format!("favori={f}\n"); }
        for r in &self.recents { t += &format!("recent={r}\n"); }
        for w in &self.waiting { t += &format!("attente={} {} {} {}\n", w.user, w.id, w.hash, w.when); }
        t
    }
}

fn step(at: usize, n: usize, i: &Input) -> usize {
    if n == 0 { return 0; }
    if i.down { (at + 1) % n } else if i.up { (at + n - 1) % n } else { at }
}
/// `at`, one step further or back among `n`.
fn turn(at: u8, n: usize, back: bool) -> u8 { ((at as usize + if back { n - 1 } else { 1 }) % n) as u8 }

/// Settings shared by the launcher and the pause menu.
#[derive(Clone, Copy, PartialEq)]
enum Page { Settings, Picture, Console, Keys, Pad, Account, Help }
struct Settings { page: Page, at: usize, waiting: bool, user: String, pass: String, /** In a game: its picture is shown beside the filters. */ game: bool, /** The folder of the games is to be chosen. */ folder: bool }
#[derive(Clone, Copy, PartialEq)]
enum Row { Full, Volume, Open(Page), Filter, Mist, Sync, All, Crop, Glasses, Fm, Boost, Rate, Place, Ahead, Fast, Covers, Defaults, Language, Own, Folder }
use Row::*;
/// In a game, then in the launcher.
const MAIN: [Row; 12] = [Full, Volume, Open(Page::Picture), Open(Page::Console), Open(Page::Keys), Open(Page::Pad), Own, Open(Page::Account), Covers, Open(Page::Help), Defaults, Language];
const HOME: [Row; 12] = [Full, Volume, Open(Page::Picture), Open(Page::Console), Open(Page::Keys), Open(Page::Pad), Folder, Open(Page::Account), Covers, Open(Page::Help), Defaults, Language];
impl Page {
    fn rows(self, c: &Config) -> &'static [Row] {
        match self { Page::Settings => if c.own.is_some() { &MAIN } else { &HOME }, Page::Picture => &[Filter, Mist, Sync, All, Crop, Glasses], Page::Console => &[Fm, Boost, Rate, Place, Ahead, Fast], _ => &[] }
    }
    fn title(self) -> &'static str {
        match self { Page::Settings => tr("REGLAGES", "SETTINGS"), Page::Picture => "IMAGE", Page::Console => tr("CONSOLE ET VITESSE", "CONSOLE AND SPEED"), Page::Keys => tr("TOUCHES", "KEYS"), Page::Pad => tr("MANETTES", "GAMEPADS"), Page::Account => "RETROACHIEVEMENTS", Page::Help => tr("AUTRES COMMANDES", "OTHER CONTROLS") }
    }
}
impl Row {
    fn name(self) -> &'static str {
        match self {
            Full => tr("PLEIN ECRAN", "FULL SCREEN"), Volume => "VOLUME", Open(p) => p.title(), Filter => tr("FILTRE", "FILTER"), Mist => tr("FONDRE LES TRAMES", "MELT DITHERING"), Sync => tr("IMAGE CALEE SUR L'ECRAN", "SYNC TO THE SCREEN"),
            All => tr("SPRITES SANS CLIGNOTER", "NO SPRITE FLICKER"), Crop => tr("CACHER LE BORD GAUCHE", "HIDE THE LEFT EDGE"), Glasses => tr("JEUX 3-D", "3-D GAMES"), Fm => tr("SON FM (JAPON)", "FM SOUND (JAPAN)"), Boost => tr("PROCESSEUR", "PROCESSOR"),
            Rate => tr("IMAGES PAR SECONDE", "FRAMES PER SECOND"), Place => "CONSOLE", Ahead => tr("REPONSE", "RESPONSE"), Fast => tr("AVANCE RAPIDE", "FAST FORWARD"), Covers => tr("JAQUETTES (INTERNET)", "COVERS (INTERNET)"),
            Defaults => tr("REGLAGES D'ORIGINE", "DEFAULT SETTINGS"), Language => "LANGUE / LANGUAGE", Own => tr("REGLAGES PROPRES A CE JEU", "SETTINGS FOR THIS GAME ONLY"), Folder => tr("DOSSIER DES JEUX", "FOLDER OF THE GAMES"),
        }
    }
    /// What it does, in a few words.
    fn about(self) -> &'static str {
        match self {
            Full => tr("F11 FAIT DE MEME. UN JEU DEMARRE TOUJOURS EN PLEIN ECRAN.", "F11 DOES THE SAME. A GAME ALWAYS STARTS IN FULL SCREEN."),
            Volume => tr("LE SON DES JEUX ET DU PROGRAMME.", "THE SOUND OF THE GAMES AND OF THE PROGRAM."),
            Open(Page::Picture) => tr("FILTRES, TRANSPARENCES, DEFILEMENT, JEUX 3-D.", "FILTERS, TRANSPARENCY, SCROLLING, 3-D GAMES."),
            Open(Page::Console) => tr("SON FM, RALENTISSEMENTS, 50 OU 60 IMAGES, TEMPS DE REPONSE.", "FM SOUND, SLOWDOWNS, 50 OR 60 FRAMES, RESPONSE TIME."),
            Open(Page::Keys) => tr("LE CLAVIER, POUR LES DEUX JOUEURS.", "THE KEYBOARD, FOR BOTH PLAYERS."),
            Open(Page::Pad) => tr("LES BOUTONS DE CHAQUE JOUEUR ET LE TIR AUTOMATIQUE.", "THE BUTTONS OF EACH PLAYER AND AUTO-FIRE."),
            Open(Page::Account) => tr("UN COMPTE GRATUIT POUR GAGNER DES SUCCES EN JOUANT.", "A FREE ACCOUNT, TO WIN ACHIEVEMENTS AS YOU PLAY."),
            Open(_) => tr("LES TOUCHES QUI SERVENT PENDANT UNE PARTIE.", "THE KEYS TO USE DURING A GAME."),
            Filter => tr("L'ASPECT DE L'IMAGE: PIXELS NETS, DESSIN LISSE, OU UN ECRAN D'EPOQUE.", "HOW THE PICTURE LOOKS: SHARP PIXELS, SMOOTH LINES, OR A SCREEN OF THAT TIME."),
            Mist => tr("LES DAMIERS DE POINTS DEVIENNENT DE VRAIES TRANSPARENCES.", "CHECKERED DOTS BECOME TRUE TRANSPARENCY."),
            Sync => tr("DEFILEMENTS REGULIERS, SI LA FREQUENCE DE L'ECRAN CONVIENT AU JEU.", "EVEN SCROLLING, WHEN THE RATE OF THE SCREEN SUITS THE GAME."),
            All => tr("MONTRE TOUS LES PERSONNAGES, MEME A PLUS DE 8 PAR LIGNE.", "SHOWS EVERY CHARACTER, EVEN BEYOND 8 ON A LINE."),
            Crop => tr("CACHE LA COLONNE QUI SCINTILLE A GAUCHE DANS CERTAINS JEUX.", "HIDES THE COLUMN THAT FLICKERS ON THE LEFT IN SOME GAMES."),
            Glasses => tr("COMMENT MONTRER LES JEUX PREVUS POUR LES LUNETTES 3-D.", "HOW TO SHOW THE GAMES MADE FOR THE 3-D GLASSES."),
            Fm => tr("LA MUSIQUE DES CONSOLES JAPONAISES, SI LE JEU EN A UNE. AU PROCHAIN DEPART.", "THE MUSIC OF JAPANESE CONSOLES, IF THE GAME HAS IT. FROM THE NEXT START."),
            Boost => tr("CONTRE LES RALENTISSEMENTS. QUELQUES JEUX PEUVENT MAL LE SUPPORTER.", "AGAINST SLOWDOWNS. A FEW GAMES MAY NOT LIKE IT."),
            Rate => tr("60 EST PLUS RAPIDE QUE 50. AU PROCHAIN DEPART DU JEU.", "60 IS FASTER THAN 50. FROM THE NEXT START OF THE GAME."),
            Place => tr("CERTAINS JEUX CHANGENT SELON LE PAYS. AU PROCHAIN DEPART DU JEU.", "SOME GAMES CHANGE WITH THE COUNTRY. FROM THE NEXT START OF THE GAME."),
            Ahead => tr("LE JEU REAGIT PLUS VITE AUX BOUTONS. DEMANDE UN PC PLUS RAPIDE.", "THE GAME ANSWERS THE BUTTONS SOONER. NEEDS A FASTER PC."),
            Fast => tr("LA VITESSE QUAND TAB EST TENU.", "THE SPEED WHILE TAB IS HELD."),
            Covers => tr("DEMANDE A INTERNET L'IMAGE DE CHAQUE JEU AFFICHE.", "ASKS THE INTERNET FOR THE PICTURE OF EACH GAME SHOWN."),
            Defaults => tr("REMET TOUT COMME AU PREMIER JOUR, SAUF LES TOUCHES ET LES MANETTES.", "PUTS EVERYTHING BACK AS ON THE FIRST DAY, EXCEPT KEYS AND GAMEPADS."),
            Language => "FRANCAIS / ENGLISH",
            Own => tr("IMAGE, CONSOLE, TOUCHES ET MANETTES CHANGEES POUR CE JEU SEULEMENT.", "PICTURE, CONSOLE, KEYS AND GAMEPADS CHANGED FOR THIS GAME ONLY."),
            Folder => tr("OU LE LANCEUR CHERCHE LES JEUX.", "WHERE THE LAUNCHER LOOKS FOR GAMES."),
        }
    }
    /// Those with several choices.
    fn turns(self) -> bool { matches!(self, Filter | Glasses | Boost | Rate | Place | Ahead | Fast | Language) }
    fn value(self, c: &Config) -> String {
        match self {
            Open(Page::Account) => if c.token.is_empty() { tr("NON CONNECTE", "NOT CONNECTED") } else { &c.user }, Open(_) | Folder => "...", Filter => names()[c.filter as usize], Glasses => glasses()[c.glasses as usize], Boost => boost()[c.boost as usize].0,
            Rate => rate()[c.rate as usize], Place => place()[c.place as usize], Ahead => ahead()[c.ahead as usize], Fast => return format!("X{}", FAST[c.fast as usize]), Language => tr("FRANCAIS", "ENGLISH"), _ => "",
        }.into()
    }
    /// Those that are on or off.
    fn switch(self, c: &mut Config) -> Option<&mut bool> { Some(match self { Full => &mut c.full, Mist => &mut c.mist, Sync => &mut c.sync, All => &mut c.all, Crop => &mut c.crop, Fm => &mut c.fm, Covers => &mut c.covers, _ => return None }) }
}
/// The other keys, on the keyboard and on the pad.
fn help() -> [(&'static str, &'static str); 10] { [(tr("PISTOLET, MOLETTE, BOULE", "LIGHT GUN, PADDLE, BALL"), tr("SOURIS", "MOUSE")), ("MENU", tr("F1 OU ECHAP", "F1 OR ESC")), (tr("PLEIN ECRAN", "FULL SCREEN"), "F11"), (tr("SAUVER L'ETAT", "SAVE STATE"), "F5"), (tr("CHARGER L'ETAT", "LOAD STATE"), "F7"), (tr("AVANCE RAPIDE", "FAST FORWARD"), tr("TENIR TAB", "HOLD TAB")),
    (tr("REVENIR EN ARRIERE", "REWIND"), tr("TENIR RETOUR", "HOLD BACKSPACE")), (tr("MANETTE: MENU", "PAD: MENU"), "SELECT+START"), (tr("MANETTE: RAPIDE", "PAD: FAST FORWARD"), tr("GACHETTE DROITE", "RIGHT TRIGGER")), (tr("MANETTE: REVENIR", "PAD: REWIND"), tr("GACHETTE GAUCHE", "LEFT TRIGGER"))] }

impl Settings {
    fn new(game: bool) -> Settings { Settings { page: Page::Settings, at: 0, waiting: false, user: String::new(), pass: String::new(), game, folder: false } }
    /// Back to the first page, on the line that led here.
    fn leave(&mut self) { *self = Settings { at: MAIN.iter().position(|&r| r == Open(self.page)).unwrap_or(0), ..Settings::new(self.game) }; }
    fn list(&self, c: &Config) -> List {
        match self.page {
            Page::Keys => List::new(N + 1, 1, false), Page::Pad => List::new(2 * JOBS + 2, 2, false), Page::Help => List::new(help().len(), 0, false),
            Page::Account => List::new(if c.token.is_empty() { 3 } else { 1 }, 3, false),
            Page::Picture => { let side = self.game; List::new(6, if side { 3 } else { 2 }, side) }
            p => List::new(p.rows(c).len(), 2, false),
        }
    }
    fn hints(&self, c: &Config) -> Vec<(&'static str, &'static str)> {
        let back = (tr("ECHAP", "ESC"), tr("RETOUR", "BACK"));
        let mut l = match self.page {
            _ if self.waiting => return vec![(tr("ECHAP", "ESC"), tr("ANNULER", "CANCEL"))],
            Page::Keys => vec![(tr("ENTREE", "ENTER"), tr("CHANGER LA TOUCHE", "CHANGE THE KEY")), back],
            Page::Pad => vec![(tr("ENTREE", "ENTER"), tr("CHANGER", "CHANGE")), (tr("RETOUR ARRIERE", "BACKSPACE"), tr("D'ORIGINE", "DEFAULT")), back],
            Page::Help => vec![back],
            Page::Account => vec![(tr("ENTREE", "ENTER"), tr("VALIDER", "CONFIRM")), back],
            p => vec![match p.rows(c)[self.at] { Open(_) | Folder => (tr("ENTREE", "ENTER"), tr("OUVRIR", "OPEN")), Defaults => (tr("ENTREE", "ENTER"), tr("VALIDER", "CONFIRM")), _ => ("< >", tr("CHANGER", "CHANGE")) }, back],
        };
        l.push(("F1", if self.game { tr("REPRENDRE LE JEU", "BACK TO THE GAME") } else { tr("FERMER", "CLOSE") }));
        l
    }
    /// True once left.
    fn update(&mut self, i: &Input, c: &mut Config) -> bool {
        // A click is Enter on its line; but the first lines of the account take letters, and the help has none to choose.
        let click = !self.waiting && self.page != Page::Help && self.list(c).mouse(i, &mut self.at, 0, false) && (self.page != Page::Account || self.at == 2 || !c.token.is_empty());
        let i = &Input { ok: i.ok || click, ..i.clone() };
        match self.page {
            Page::Keys => {
                if self.waiting {
                    match i.key { Some(0x1B) => self.waiting = false, Some(0x70) => {} Some(k) => { c.keys[self.at] = k; self.waiting = false; } None => {} }
                    return false;
                }
                if i.back { self.leave(); return false; }
                if i.ok { if self.at == N { c.keys = [0; N]; } else { self.waiting = true; } }
                self.at = step(self.at, N + 1, i);
            }
            Page::Pad => {
                if self.waiting {
                    if i.key == Some(0x1B) { self.waiting = false; }
                    if let Some(b) = i.pad { c.pad[self.at / JOBS][self.at % JOBS] = b + 1; self.waiting = false; }
                    return false;
                }
                if i.back { self.leave(); return false; }
                match self.at {
                    k if k < 2 * JOBS => if i.ok { self.waiting = true; } else if i.erase { c.pad[k / JOBS][k % JOBS] = 0; },
                    k if k == 2 * JOBS => if i.ok || i.left || i.right { c.dead = turn(c.dead, DEAD.len(), i.left); },
                    _ => if i.ok { (c.pad, c.dead) = ([[0; JOBS]; 2], 2); },
                }
                self.at = step(self.at, 2 * JOBS + 2, i);
            }
            Page::Account => {
                if i.back { self.leave(); return false; }
                if !c.token.is_empty() { if i.ok { c.token.clear(); c.said.clear(); } return false; }
                let field = match self.at { 0 => Some(&mut self.user), 1 => Some(&mut self.pass), _ => None };
                if let Some(f) = field { if i.erase { f.pop(); } if f.chars().count() < 64 { *f += &i.text; } }
                if i.ok {
                    if self.at < 2 { self.at += 1; }
                    else if !self.user.is_empty() && !self.pass.is_empty() { c.ask = Some((self.user.trim().into(), std::mem::take(&mut self.pass))); c.said = tr("CONNEXION...", "CONNECTING...").into(); }
                    else { c.said = tr("NOM ET MOT DE PASSE, SVP", "NAME AND PASSWORD, PLEASE").into(); }
                    return false;
                }
                self.at = step(self.at, 3, &Input { down: i.down || i.menu, ..i.clone() });
            }
            Page::Help => if i.back || i.ok { self.leave(); },
            _ => {
                if i.back { if self.page == Page::Settings { return true; } self.leave(); return false; }
                let rows = self.page.rows(c);
                let less = i.left;
                if i.right || i.ok || less {
                    match rows[self.at] {
                        Volume => c.volume = if less { c.volume.saturating_sub(1) } else if i.ok && c.volume == 10 { 0 } else { (c.volume + 1).min(10) },
                        Filter => c.filter = turn(c.filter, names().len(), less),
                        Glasses => c.glasses = turn(c.glasses, glasses().len(), less),
                        Boost => c.boost = turn(c.boost, boost().len(), less),
                        Rate => c.rate = turn(c.rate, rate().len(), less),
                        Place => c.place = turn(c.place, place().len(), less),
                        Ahead => c.ahead = turn(c.ahead, ahead().len(), less),
                        Fast => c.fast = turn(c.fast, FAST.len(), less),
                        Language => { c.english = !c.english; lang::set(c.english); }
                        Own => c.part(),
                        // The keys stay: they have their own line for that.
                        Defaults => { let (d, keys, pad, dead) = (Config::default(), c.keys, c.pad, c.dead); c.take(&d.game()); (c.volume, c.fast, c.sync, c.keys, c.pad, c.dead) = (d.volume, d.fast, d.sync, keys, pad, dead); }
                        Open(page) => if i.ok { *self = Settings { page, user: c.user.clone(), ..Settings::new(self.game) }; return false; },
                        Folder => self.folder = i.ok,
                        row => if let Some(b) = row.switch(c) { *b = !*b; },
                    }
                }
                self.at = step(self.at, rows.len(), i);
            }
        }
        false
    }
    /// `view`: a part of the game through the filter chosen, and its width.
    fn draw(&self, s: &mut Screen, c: &Config, tick: u32, view: Option<&(Vec<u32>, usize)>) {
        let line = |a: &str, b: &str| (a.to_string(), b.to_string());
        let l = &self.list(c);
        match self.page {
            Page::Settings | Page::Picture | Page::Console => {
                let rows = self.page.rows(c);
                let lines: Vec<_> = rows.iter().enumerate().map(|(k, r)| { let v = r.value(c); line(r.name(), &if k == self.at && r.turns() { format!("< {v} >") } else { v }) }).collect();
                menu(s, l, self.page.title(), &lines, self.at, tick, rows[self.at].about());
                let mut c = c.clone();
                for (k, row) in rows.iter().enumerate() {
                    let (x, y) = (l.end(), l.line(k) + l.step / 2 - 5);
                    if *row == Volume { for k in 0..10 { let h = 1 + k * 7 / 9; rect(s, x - 58 + k * 6, y + 8 - h, 4, h + 1, if k < c.volume as i32 { GOLD } else { GREY }); } }
                    let on = if *row == Own { c.own == Some(true) } else if let Some(&mut b) = row.switch(&mut c) { b } else { continue };
                    round(s, x - 22, y, 22, 10, 5, if on { 0x4FB860 } else { GREY });
                    round(s, if on { x - 11 } else { x - 21 }, y + 1, 10, 8, 4, WHITE);
                }
                if let (Page::Picture, Some((d, w))) = (self.page, view) {
                    let (x, y, w, h) = (368, l.y + 20, *w, (d.len() / w) as i32);
                    round(s, x - 5, y - 5, w as i32 / D + 10, h / D + 10, 6, EDGE);
                    paste(s, PW, [x * D, y * D, w as i32, h], d, w);
                    middle(s, x + w as i32 / D / 2, y + h / D + 12, if c.filter == crate::filter::CURVED { tr("APERCU, SANS LE BOMBE", "PREVIEW, WITHOUT THE CURVE") } else { tr("APERCU DU JEU", "PREVIEW OF THE GAME") }, PALE);
                }
            }
            Page::Keys => {
                let mut t: Vec<_> = (0..N).map(|b| (buttons()[b].to_string(), if self.waiting && b == self.at { tr("APPUYEZ...", "PRESS...").into() } else { own_key(c, b) })).collect();
                t.push(line(tr("REMETTRE A ZERO", "RESET"), ""));
                menu(s, l, self.page.title(), &t, self.at, tick, tr("F1 RESTE LA TOUCHE DU MENU", "F1 REMAINS THE KEY OF THE MENU"));
            }
            Page::Pad => {
                let mut t: Vec<_> = (0..2 * JOBS).map(|k| (trf!("J{} {}", "P{} {}", k / JOBS + 1, jobs()[k % JOBS]), match c.pad[k / JOBS][k % JOBS] { _ if self.waiting && k == self.at => tr("APPUYEZ...", "PRESS...").into(), 0 => USUAL[k % JOBS].to_string(), b => PAD[b as usize - 1].into() })).collect();
                t.push(line(tr("JEU DU STICK", "STICK DEAD ZONE"), &format!("{} %", DEAD[c.dead as usize])));
                t.push(line(tr("REMETTRE A ZERO", "RESET"), ""));
                menu(s, l, self.page.title(), &t, self.at, tick, if self.waiting { tr("APPUYEZ SUR LE BOUTON DE LA MANETTE", "PRESS THE BUTTON OF THE PAD") } else { tr("ENTREE, PUIS LE BOUTON VOULU SUR LA MANETTE. AUTO: APPUIE TOUT SEUL TANT QU'IL EST TENU.", "ENTER, THEN THE BUTTON YOU WANT ON THE PAD. AUTO: PRESSES BY ITSELF WHILE HELD.") });
            }
            Page::Help => menu(s, l, self.page.title(), &help().map(|l| line(l.0, l.1)), usize::MAX, tick, ""),
            Page::Account => {
                let blink = |k: usize| if self.at == k && tick / 20 % 2 == 0 { "_" } else { "" };
                let end = |t: String| { let n = t.chars().count(); t.chars().skip(n.saturating_sub(26)).collect::<String>() };
                let t = if c.token.is_empty() { vec![(tr("NOM", "NAME").into(), end(format!("{}{}", self.user, blink(0)))), (tr("MOT DE PASSE", "PASSWORD").into(), end(format!("{}{}", "*".repeat(self.pass.chars().count()), blink(1)))), line(tr("SE CONNECTER", "LOG IN"), "")] } else { vec![line(tr("SE DECONNECTER", "LOG OUT"), &c.user)] };
                menu(s, l, "RETROACHIEVEMENTS", &t, if c.token.is_empty() { self.at } else { 0 }, tick, tr("LE MOT DE PASSE N'EST PAS CONSERVE", "THE PASSWORD IS NOT KEPT"));
                middle(s, 320, l.line(l.n) + 33, &c.said, GOLD);
            }
        }
    }
}

/// Writes a message at the bottom left of a finished picture, `w` dots wide.
pub fn stamp(dots: &mut [u32], w: usize, t: &str) {
    let h = (dots.len() / w) as i32;
    let size = (h / 240).max(1);
    fill(dots, w, 8 * size, h - 20 * size, (t.chars().count() as i32 * 8 + 4) * size, 12 * size, BLACK);
    for (k, c) in t.chars().enumerate() { letter(dots, w, (10 + k as i32 * 8) * size, h - 18 * size, fold(c), WHITE, size); }
}

/// Pictures by name: achievements, covers, mods. Width, then dots; none when they cannot be had.
pub type Pictures = HashMap<String, Option<(usize, Vec<u32>)>>;
/// An achievement just won: slides in at the top, stays, and leaves.
pub struct Toast { pub title: String, pub text: String, pub badge: String, pub at: u32 }
impl Toast {
    const MOVE: u32 = 20;
    const STAY: u32 = 240;
    pub fn new(title: String, text: String, badge: String) -> Toast { Toast { title, text, badge, at: 0 } }
    /// Over a finished picture, `w` dots wide; false once it is over.
    pub fn draw(&mut self, dots: &mut [u32], w: usize, badges: &Pictures) -> bool {
        let (wide, size) = (w as i32, (dots.len() as i32 / w as i32 / 240).max(1));
        // On a narrow window the end of the words goes.
        let n = (((wide / size - 60) / 8).max(4) as usize).min(self.title.chars().count().max(self.text.chars().count()).clamp(16, 38));
        let (tw, th) = ((n as i32 * 8 + 48) * size, 40 * size);
        let shown = slow(self.at + 1, Self::MOVE) - slow(self.at.saturating_sub(Self::MOVE + Self::STAY), Self::MOVE);
        let (x, y) = ((wide - tw) / 2, (shown * (th + 8 * size) as f32) as i32 - th);
        fill(dots, w, x - size, y - size, tw + 2 * size, th + 2 * size, GOLD);
        fill(dots, w, x, y, tw, th, BLACK);
        match badges.get(&self.badge) {
            // It turns twice on itself.
            Some(Some((bw, b))) => { let bs = ((32 * size) as f32 * (slow(self.at.saturating_sub(Self::MOVE / 2), 50) * std::f32::consts::TAU).cos().abs()) as i32; paste(dots, w, [x + 20 * size - bs / 2, y + 4 * size, bs, 32 * size], b, *bw); }
            _ => letter(dots, w, x + 8 * size, y + 8 * size, STAR, GOLD, 3 * size),
        }
        for (t, dy, c) in [(&self.title, 9, GOLD), (&self.text, 23, WHITE)] {
            for (k, ch) in fitted(t, n, Some(self.at)).chars().enumerate() { letter(dots, w, x + (42 + k as i32 * 8) * size, y + dy * size, fold(ch), c, size); }
        }
        // A light crosses it, and stars fly out of the badge.
        let gleam = x + (self.at as i32 - Self::MOVE as i32) * 9 * size;
        let tall = (dots.len() / w) as i32;
        for j in (-y).max(0)..th.min(tall - y) {
            let row = (y + j) as usize * w;
            let at = |v: i32| row + v.clamp(x.max(0), (x + tw).min(wide)) as usize;
            for c in &mut dots[at(gleam - j)..at(gleam - j + 14 * size)] { *c = blend(*c, WHITE, 90); }
        }
        let t = slow(self.at.saturating_sub(Self::MOVE), 45);
        if t > 0.0 && t < 0.98 {
            for k in 0..12 {
                let (sin, cos) = (k as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                let far = t * (if k % 2 == 0 { 70 } else { 46 } * size) as f32;
                letter(dots, w, x + 16 * size + (cos * far) as i32, y + 16 * size + (sin * far) as i32, STAR, if k % 2 == 0 { GOLD } else { WHITE }, size);
            }
        }
        self.at += 1;
        self.at < 2 * Self::MOVE + Self::STAY
    }
}

/// The picture kept with a state, of the size of the screen of the console.
pub struct Slot { pub shot: Vec<u32>, pub wide: usize, /** Seconds since then. */ pub age: u64 }
pub type Slots = [Option<Slot>; SLOTS];
fn ago(age: u64) -> String { match age { 0..60 => tr("A L'INSTANT", "JUST NOW").into(), a @ 60..3600 => trf!("IL Y A {} MIN", "{} MIN AGO", a / 60), a @ 3600..86400 => trf!("IL Y A {} H", "{} H AGO", a / 3600), a => trf!("IL Y A {} J", "{} D AGO", a / 86400) } }

/// Two notes go up when a state is saved, down when it comes back, for `n` samples of `rate` a second.
pub fn chime(up: bool, rate: u32) -> Vec<[i16; 2]> {
    let n = rate / 5;
    (0..n).map(|k| {
        let first = k < n / 3;
        let t = (if first { k } else { k - n / 3 }) as f32 / rate as f32;
        let v = (t * if first == up { 784.0 } else { 1175.0 } * std::f32::consts::TAU).sin() * (-t * 22.0).exp() * 5000.0;
        [v as i16; 2]
    }).collect()
}

/// From 0 to 1, slower and slower.
fn slow(at: u32, n: u32) -> f32 { let t = 1.0 - (at as f32 / n as f32).min(1.0); 1.0 - t * t * t }
/// Size of the `k`th picture of a page opened `open` pictures ago: one after the other, each a little too large before it settles.
fn pop(open: u32, k: usize) -> f32 { let t = ((open as f32 - k as f32 * 2.0) / 16.0).clamp(0.0, 1.0) - 1.0; 1.0 + 2.7 * t * t * t + 1.7 * t * t }
fn between(a: [i32; 4], b: [i32; 4], t: f32) -> [i32; 4] { std::array::from_fn(|k| a[k] + ((b[k] - a[k]) as f32 * t).round() as i32) }

/// Over the game: the picture shrinks into a card when a state is saved, and grows out of it when it comes back.
/// Each picture comes with its width.
pub struct Effect { save: bool, slot: usize, before: (Vec<u32>, usize), after: (Vec<u32>, usize), at: u32 }
impl Effect {
    /// Pictures for the card to move, for it to be read, and to leave.
    const MOVE: u32 = 24;
    const STAY: u32 = 80;
    const LEAVE: u32 = 14;
    pub fn saved(slot: usize, shot: (Vec<u32>, usize)) -> Effect { Effect { save: true, slot, before: (vec![], 0), after: shot, at: 0 } }
    /// From the picture that is left to the one of the state.
    pub fn loaded(slot: usize, mut before: (Vec<u32>, usize), after: (Vec<u32>, usize)) -> Effect { tint(&mut before.0, 0, 128); Effect { save: false, slot, before, after, at: 0 } }
    /// The game waits until its picture is there.
    pub fn holds(&self) -> bool { !self.save && self.at < Self::MOVE }
    /// Over a finished picture, `w` dots wide; false once it is over.
    pub fn draw(&mut self, dots: &mut [u32], w: usize) -> bool {
        let (wide, h) = (w as i32, (dots.len() / w) as i32);
        let size = (h / 240).max(1);
        let color = CARD[self.slot % SLOTS];
        // The name goes below the card.
        let name = trf!("ETAT {} {}", "STATE {} {}", self.slot + 1, if self.save { tr("SAUVE", "SAVED") } else { tr("CHARGE", "LOADED") });
        let cw = (name.len() as i32 * 8 + 28) * size;
        let (bar, ch) = (16 * size, cw * h / wide);
        let away = slow((self.at + 1).saturating_sub(Self::MOVE + Self::STAY), Self::LEAVE);
        let x = wide - cw - 8 * size + (away * (cw + 12 * size) as f32) as i32;
        let (full, card) = ([0, 0, wide, h], [x, h - ch - bar - 8 * size, cw, ch]);
        let t = slow(self.at, Self::MOVE);
        let place = if self.save { between(full, card, t) } else { between(card, full, t * t) };
        if self.holds() {
            paste(dots, w, full, &self.before.0, self.before.1);
        }
        if self.save || self.holds() {
            let [x, y, cw, ch] = place;
            let edge = 2 * size;
            fill(dots, w, x - edge, y - edge, cw + 2 * edge, ch + 2 * edge, color);
            paste(dots, w, place, &self.after.0, self.after.1);
        }
        if !self.holds() && self.at >= Self::MOVE * 2 / 3 {
            let (x, y) = (card[0] - 2 * size, h - bar - 8 * size);
            fill(dots, w, x, y, cw + 4 * size, bar, color);
            fill(dots, w, x + 2 * size, y + 2 * size, cw, bar - 4 * size, BLACK);
            for (k, c) in name.chars().enumerate() { letter(dots, w, x + (8 + k as i32 * 8) * size, y + 4 * size, fold(c), WHITE, size); }
        }
        // A single soft flash.
        let flash = if self.save { 8u32.saturating_sub(self.at) * 14 } else { 0 };
        if flash > 0 { share(dots, w, |_, part| tint(part, WHITE, flash)); }
        self.at += 1;
        self.at < Self::MOVE + Self::STAY + Self::LEAVE
    }
}

/// Choice of a place for a state, over a paused game: cards that slide, the chosen one in front.
struct Picker { save: bool, at: usize, /** Where the cards are, on their way to `at`. */ glide: f32, tick: u32, refused: u32 }
impl Picker {
    fn new(save: bool, at: usize) -> Picker { Picker { save, at, glide: at as f32, tick: 0, refused: 0 } }
    /// The place chosen, or none to leave.
    fn update(&mut self, i: &Input, slots: &Slots) -> Option<Option<usize>> {
        self.tick += 1;
        self.refused = self.refused.saturating_sub(1);
        self.glide += (self.at as f32 - self.glide) * 0.25;
        if i.back { return Some(None); }
        if i.ok { if self.save || slots[self.at].is_some() { return Some(Some(self.at)); } self.refused = 16; }
        // A click beside the one in front goes there.
        let side = i.mouse.filter(|_| i.click).map_or(0, |m| (m[0] > 440) as i32 - (m[0] < 200) as i32);
        if i.click && side == 0 { return self.update(&Input { ok: true, ..Default::default() }, slots); }
        if (i.right || i.down || side > 0) && self.at + 1 < SLOTS { self.at += 1; } else if (i.left || i.up || side < 0) && self.at > 0 { self.at -= 1; }
        None
    }
    fn draw(&self, s: &mut Screen, slots: &Slots, shape: (usize, usize)) {
        for (y, h) in [(36, 26), (288, 48)] { rect(s, 0, y, W as i32, h, BLACK); rect(s, 0, y, W as i32, 1, CARD[self.at]); rect(s, 0, y + h - 1, W as i32, 1, CARD[self.at]); }
        middle(s, 320, 45, if self.save { tr("SAUVER L'ETAT", "SAVE STATE") } else { tr("CHARGER L'ETAT", "LOAD STATE") }, WHITE);
        // The farthest first: those in front cover them.
        let mut order: Vec<usize> = (0..SLOTS).collect();
        order.sort_by(|&a, &b| (b as f32 - self.glide).abs().total_cmp(&(a as f32 - self.glide).abs()));
        let high = 168.0;
        let wide = high * shape.0 as f32 / shape.1 as f32;
        for k in order {
            let d = k as f32 - self.glide;
            let near = 1.0 - d.abs().min(1.0);
            let grow = 0.52 + 0.48 * near - 0.05 * (d.abs() - 1.0).clamp(0.0, 3.0);
            // They come up one after the other; an empty one shakes its head.
            let up = (240.0 * (1.0 - slow(self.tick.saturating_sub(k as u32 * 3), 18))) as i32;
            let shake = if k == self.at && self.refused > 0 { [0, 4, 0, -4][self.refused as usize % 4] } else { 0 };
            let side = d.clamp(-1.0, 1.0) * wide * 0.78 + (d - d.clamp(-1.0, 1.0)) * wide * 0.4;
            let (w, h) = ((wide * grow) as i32, (high * grow) as i32);
            let (x, y) = (320 + side as i32 - w / 2 + shake, 174 - h / 2 + up);
            let edge = if near > 0.5 { 3 } else { 1 };
            rect(s, x - edge, y - edge, w + 2 * edge, h + 2 * edge, blend(EDGE, CARD[k], (near * 256.0) as u32));
            match &slots[k] {
                Some(l) => paste(s, PW, [x, y, w, h].map(|v| v * D), &l.shot, l.wide),
                None => { rect(s, x, y, w, h, PANEL); middle(s, x + w / 2, y + h / 2 - 4, tr("VIDE", "EMPTY"), GREY); }
            }
            let dark = ((1.0 - near) * 130.0) as u32;
            shade(s, [x, y, w, h].map(|v| v * D), dark);
            rect(s, x, y, 14, 14, CARD[k]);
            glyph(s, x + 3, y + 3, b'1' + k as u8, BLACK, 1);
        }
        middle(s, 320, 296, &slots[self.at].as_ref().map_or(tr("EMPLACEMENT VIDE", "EMPTY SLOT").into(), |l| ago(l.age)), WHITE);
        for k in 0..SLOTS { let on = k == self.at; rect(s, 320 - SLOTS as i32 * 6 + k as i32 * 12 + 2, 309, 8, 3, if on { CARD[k] } else { EDGE }); }
        hints(s, 317, &[("< >", tr("CHOISIR", "CHOOSE")), (tr("ENTREE", "ENTER"), if self.save { tr("SAUVER ICI", "SAVE HERE") } else { tr("CHARGER", "LOAD") }), (tr("ECHAP", "ESC"), tr("RETOUR", "BACK"))]);
    }
}
/// The picture of a game among the menus.
pub fn picture(s: &mut Screen, from: &Source, (x, y, w, h): (usize, usize, usize, usize), dark: bool) {
    let d: Vec<u32> = (0..from.w * from.h).map(|k| { let c = from.small(k % from.w, k / from.w, from.w, from.h); if dark { c >> 2 & 0x3F3F3F } else { c } }).collect();
    paste(s, PW, [x, y, w, h].map(|v| (v * DOTS) as i32), &d, from.w);
}

/// Where a list is: its frame, and its `n` lines, `step` apart.
#[derive(Clone, Copy)]
struct List { x: i32, y: i32, w: i32, h: i32, step: i32, n: usize }
impl List {
    /// `below`: lines of words under it. `side`: on the left, to leave room for a picture.
    fn new(n: usize, below: i32, side: bool) -> List {
        let (w, step) = (if side { 336 } else { 400 }, if n > 12 { 16 } else { 19 });
        let h = 40 + n as i32 * step + if below > 0 { 8 + below * 12 } else { 0 };
        List { x: if side { 16 } else { (W as i32 - w) / 2 }, y: 32 + (306 - h).max(0) / 2, w, h, step, n }
    }
    fn line(&self, k: usize) -> i32 { self.y + 34 + k as i32 * self.step }
    /// Where the values end.
    fn end(&self) -> i32 { self.x + self.w - 18 }
    /// The mouse chooses a line; true if it was clicked. In a list that scrolls, only a click does: it would run away otherwise.
    fn mouse(&self, i: &Input, at: &mut usize, from: usize, scrolls: bool) -> bool {
        let Some(k) = (0..self.n).find(|&k| i.over([self.x, self.line(k), self.w, self.step])) else { return false };
        if i.click || !scrolls { *at = from + k; }
        i.click
    }
}
/// A window with a title and lines; `note`: about the chosen one, below.
fn menu(s: &mut Screen, l: &List, title: &str, lines: &[(String, String)], at: usize, tick: u32, note: &str) {
    round(s, l.x + 4, l.y + 5, l.w, l.h, 8, BLACK);
    panel(s, l.x, l.y, l.w, l.h, EDGE);
    middle(s, l.x + l.w / 2, l.y + 10, &fitted(title, l.w as usize / 8 - 4, Some(tick)), GOLD);
    rect(s, l.x + 12, l.y + 25, l.w - 24, 1, COLOR);
    for (k, (name, value)) in lines.iter().enumerate() {
        let (top, on) = (l.line(k), k == at);
        if on { round(s, l.x + 8, top, l.w - 16, l.step, 5, EDGE); round(s, l.x + 8, top + 2, 4, l.step - 4, 2, COLOR); }
        let y = top + l.step / 2 - 4;
        text(s, l.x + 20, y, name, if on { WHITE } else { PALE });
        text(s, l.end() - value.chars().count() as i32 * 8, y, value, if on { GOLD } else { PALE });
    }
    for (k, t) in wrapped(note, l.w as usize / 8 - 4).iter().enumerate() { middle(s, l.x + l.w / 2, l.line(l.n) + 9 + k as i32 * 12, t, PALE); }
}
/// What the keys do here, at the bottom: each key drawn as one.
fn hints(s: &mut Screen, y: i32, l: &[(&str, &str)]) {
    let wide = |t: &str| t.chars().count() as i32 * 8;
    let mut x = (W as i32 - l.iter().map(|(k, t)| wide(k) + wide(t) + 12).sum::<i32>() - 12 * (l.len() as i32 - 1)) / 2;
    for (k, t) in l {
        round(s, x, y, wide(k) + 8, 14, 3, GREY);
        round(s, x, y, wide(k) + 8, 12, 3, EDGE);
        text(s, x + 4, y + 2, k, WHITE);
        text(s, x + wide(k) + 12, y + 2, t, PALE);
        x += wide(k) + wide(t) + 24;
    }
}

/// The achievements of the game by their badges: in grey until they are won.
struct Trophies { at: usize, tick: u32, /** Pictures since it opened. */ open: u32, glide: f32 }
impl Trophies {
    const WIDE: usize = 7;
    fn draw(&self, s: &mut Screen, book: &Book, art: &Pictures) {
        let Some(chosen) = book.list.get(self.at) else { return };
        let picture = |name: &str| art.get(name).and_then(|p| p.as_ref());
        shade(s, [0, 0, PW as i32, PH as i32], 120);
        let from = self.glide.floor() as usize * Self::WIDE;
        for k in (from..(from + 4 * Self::WIDE).min(book.list.len())).filter(|&k| k != self.at).chain([self.at]) {
            let (t, on) = (&book.list[k], k == self.at);
            let grow = if on { (slow(self.tick, 10) * 9.0) as i32 } else { 0 };
            // Badges are 64 dots wide: twice that keeps them sharp.
            let (x, y) = ((72 + (k % Self::WIDE) as i32 * 72) * D, 58 * D + (((k / Self::WIDE) as f32 - self.glide) * 72.0 * D as f32) as i32);
            let size = ((64 * D + 2 * grow) as f32 * pop(self.open, k - from)) as i32;
            if size < 8 { continue; }
            let (x, y) = (x + 32 * D - size / 2, y + 32 * D - size / 2);
            let edge = if on { 6 } else { 3 };
            let light = blend(if t.got { GOLD } else { GREY }, WHITE, if on { (70.0 + 70.0 * (self.tick as f32 * 0.08).sin()) as u32 } else { 0 });
            fill(s, PW, x - edge, y - edge, size + 2 * edge, size + 2 * edge, if on || t.got { light } else { EDGE });
            match picture(&t.badge) {
                Some((w, d)) if t.got => paste(s, PW, [x, y, size, size], d, *w),
                Some((w, d)) => { let grey: Vec<u32> = d.iter().map(|c| ((c >> 16 & 255) * 2 + (c >> 8 & 255) * 5 + (c & 255)) / 16 * 0x010101).collect(); paste(s, PW, [x, y, size, size], &grey, *w); }
                None => { fill(s, PW, x, y, size, size, PANEL); letter(s, PW, x + size / 4, y + size / 4, STAR, if t.got { GOLD } else { EDGE }, size / 16); }
            }
        }
        // The game and how much of it is done, over the top of the badges.
        let (got, all) = (book.got(), book.list.len());
        let points = |won: bool| book.list.iter().filter(|t| t.got || !won).map(|t| t.points).sum::<u32>();
        rect(s, 0, 0, W as i32, 50, BLACK);
        rect(s, 0, 50, W as i32, 1, GOLD);
        if let Some((w, d)) = picture(&book.icon) { paste(s, PW, [8, 6, 38, 38].map(|v| v * D), d, *w); }
        text(s, 56, 8, &fitted(&book.title, 70, Some(self.tick)), GOLD);
        text(s, 56, 21, &trf!("{got} SUCCES SUR {all}   {} POINTS SUR {}", "{got} OF {all} ACHIEVEMENTS   {} OF {} POINTS", points(true), points(false)), PALE);
        round(s, 56, 35, 572, 8, 4, EDGE);
        if got > 0 { round(s, 56, 35, (572.0 * got as f32 / all as f32 * slow(self.open, 60)).max(8.0) as i32, 8, 4, GOLD); }
        // The chosen one, below.
        rect(s, 0, 276, W as i32, 84, BLACK);
        rect(s, 0, 276, W as i32, 1, GOLD);
        text(s, 16, 285, &fitted(&chosen.title, 58, Some(self.tick)), if chosen.got { GOLD } else { WHITE });
        let points = format!("{} POINTS", chosen.points);
        text(s, W as i32 - 16 - points.len() as i32 * 8, 285, &points, PALE);
        for (k, l) in wrapped(&chosen.text, 76).iter().take(3).enumerate() { text(s, 16, 301 + k as i32 * 12, l, PALE); }
        let measured = chosen.trigger.as_ref().and_then(|t| t.measured).filter(|m| m.1 > 0 && !chosen.got);
        let state = match measured { _ if chosen.got => tr("GAGNE", "WON").into(), Some((n, of)) => trf!("{} SUR {of}", "{} OF {of}", n.min(of)), None if chosen.trigger.is_none() => tr("NON PRIS EN CHARGE", "NOT SUPPORTED").into(), None => tr("A GAGNER", "TO WIN").to_string() };
        text(s, 16, 345, &state, if chosen.got { GOLD } else { GREY });
        if let Some((n, of)) = measured { let x = 28 + state.len() as i32 * 8; let w = 624 - x; round(s, x, 345, w, 7, 3, EDGE); let full = (w as u64 * n.min(of) as u64 / of as u64) as i32; if full > 5 { round(s, x, 345, full, 7, 3, 0x4FB860); } }
    }
}

/// The cheat codes of the game. `new`: the code and the name being typed.
struct Codes { at: usize, new: Option<[String; 2]>, wrong: bool }
impl Codes {
    /// Lines on the screen.
    const TALL: usize = 14;
    fn list(&self, n: usize) -> List { if self.new.is_some() { List::new(3, 6, false) } else { List::new((n + 1).min(Self::TALL), 1, false) } }
    fn from(&self) -> usize { if self.new.is_some() { 0 } else { (self.at + 1).saturating_sub(Self::TALL) } }
    fn hints(&self, n: usize) -> Vec<(&'static str, &'static str)> {
        let (enter, back) = (tr("ENTREE", "ENTER"), (tr("ECHAP", "ESC"), tr("RETOUR", "BACK")));
        if self.new.is_some() { vec![(enter, tr("SUIVANT", "NEXT")), (tr("ECHAP", "ESC"), tr("ANNULER", "CANCEL"))] }
        else if self.at < n { vec![(enter, tr("ACTIVER OU ARRETER", "ON OR OFF")), (tr("SUPPR", "DEL"), tr("EFFACER", "DELETE")), back] } else { vec![(enter, tr("AJOUTER", "ADD")), back] }
    }
    /// True once left.
    fn update(&mut self, i: &Input, l: &mut Vec<Cheat>) -> bool {
        // Among the fields, a click goes to one; only the last line answers it.
        let from = self.from();
        let click = self.list(l.len()).mouse(i, &mut self.at, from, l.len() + 1 > Self::TALL) && (self.new.is_none() || self.at == 2);
        let i = &Input { ok: i.ok || click, ..i.clone() };
        if let Some(new) = &mut self.new {
            if i.back { *self = Codes { at: l.len(), new: None, wrong: false }; return false; }
            if let Some(f) = new.get_mut(self.at) {
                if i.erase { f.pop(); }
                let most = [400, 40][self.at];
                f.extend(i.text.chars().filter(|c| self.at == 1 || !c.is_whitespace()).take(most - f.chars().count().min(most)));
            }
            if !i.ok { self.at = step(self.at, 3, i); }
            else if self.at < 2 { self.at += 1; }
            else if cheats::decode(&new[0]).is_none() { (self.at, self.wrong) = (0, true); }
            else {
                l.push(Cheat { code: new[0].to_uppercase(), name: new[1].trim().into(), on: true });
                *self = Codes { at: l.len() - 1, new: None, wrong: false };
            }
            return false;
        }
        if i.back { return true; }
        if self.at >= l.len() { if i.ok { *self = Codes { at: 0, new: Some(Default::default()), wrong: false }; return false; } }
        else if i.erase || i.key == Some(0x2E) { l.remove(self.at); }
        else if i.ok || i.left || i.right { l[self.at].on ^= true; }
        self.at = step(self.at, l.len() + 1, i);
        false
    }
    fn draw(&self, s: &mut Screen, l: &[Cheat], tick: u32) {
        if let Some(new) = &self.new {
            let field = |k: usize| { let t = format!("{}{}", new[k], if self.at == k && tick / 20 % 2 == 0 { "_" } else { "" }); let n = t.chars().count(); t.chars().skip(n.saturating_sub(26)).collect::<String>() };
            let place = self.list(0);
            menu(s, &place, tr("NOUVEAU CODE", "NEW CODE"), &[("CODE".into(), field(0)), (tr("NOM", "NAME").into(), field(1)), (tr("AJOUTER", "ADD").into(), String::new())], self.at, tick, "");
            let y = place.line(3) + 9;
            if self.wrong { middle(s, 320, y, tr("CE CODE N'EST PAS VALABLE", "THIS CODE IS NOT VALID"), GOLD); }
            for (k, t) in ["GAME GENIE: 123-456  123-456-789", "ACTION REPLAY: 00C0-A103", tr("ADRESSE ET VALEUR: C0A1:03", "ADDRESS AND VALUE: C0A1:03"), tr("PLUSIEURS CODES ENSEMBLE: 123-456+789-ABC", "SEVERAL CODES TOGETHER: 123-456+789-ABC")].into_iter().enumerate() { middle(s, 320, y + 16 + k as i32 * 12, t, PALE); }
            return;
        }
        let mut lines: Vec<_> = l.iter().enumerate().map(|(k, c)| {
            let state = if cheats::decode(&c.code).is_none() { tr("ILLISIBLE", "UNREADABLE") } else if c.on { tr("ACTIF", "ON") } else { tr("ARRETE", "OFF") };
            (fitted(if c.name.is_empty() { &c.code } else { &c.name }, 27, (k == self.at).then_some(tick)), state.to_string())
        }).collect();
        lines.push((tr("AJOUTER UN CODE", "ADD A CODE").into(), String::new()));
        let from = self.from();
        let code = l.get(self.at).map_or(tr("GAME GENIE, ACTION REPLAY, OU ADRESSE ET VALEUR", "GAME GENIE, ACTION REPLAY, OR ADDRESS AND VALUE").into(), |c| fitted(&c.code, 46, Some(tick)));
        menu(s, &self.list(l.len()), tr("CODES DE TRICHE", "CHEAT CODES"), &lines[from..lines.len().min(from + Self::TALL)], self.at - from, tick, "");
        let place = self.list(l.len());
        middle(s, 320, place.line(place.n) + 9, &code, GOLD);
    }
}

#[derive(PartialEq, Debug)]
pub enum Choice { Stay, Resume, Save(usize), Load(usize), Reset, Quit }
/// Menu shown over a paused game.
pub struct Pause { at: usize, settings: Option<Settings>, picker: Option<Picker>, trophies: Option<Trophies>, codes: Option<Codes>, slots: Slots, slot: usize, from_launcher: bool, /** Cheat codes of the game. */ pub cheats: Vec<Cheat>,
    /// Pictures since it opened, where the mark is on its way to `at`, and whether starting again was asked once.
    open: u32, glide: f32, sure: bool }
impl Pause {
    /// `slot`: the last place used.
    pub fn new(from_launcher: bool, slots: Slots, slot: usize, cheats: Vec<Cheat>) -> Pause { Pause { at: 0, settings: None, picker: None, trophies: None, codes: None, slots, slot, from_launcher, cheats, open: 0, glide: 0.0, sure: false } }
    /// Where a line is.
    fn line(k: usize) -> [i32; 4] { [24, 60 + k as i32 * 33, 230, 28] }
    pub fn update(&mut self, i: &Input, c: &mut Config, book: &Book) -> Choice {
        self.open += 1;
        self.glide += (self.at as f32 - self.glide) * 0.35;
        if i.toggle { return Choice::Resume; }
        let i = &Input { back: i.back || i.away, ..i.clone() };
        if let Some(p) = &mut self.settings { if p.update(i, c) { self.settings = None; } return Choice::Stay; }
        if let Some(p) = &mut self.codes { if p.update(i, &mut self.cheats) { self.codes = None; } return Choice::Stay; }
        if let Some(t) = &mut self.trophies {
            t.tick += 1;
            let (at, last) = (t.at, book.list.len().saturating_sub(1));
            t.at = if i.page_down { (at + 3 * Trophies::WIDE).min(last) } else if i.page_up { at.saturating_sub(3 * Trophies::WIDE) } else { walk(at.min(last), last + 1, Trophies::WIDE, i) };
            t.open += 1;
            t.glide += (first(t.at, last + 1, Trophies::WIDE) as f32 - t.glide) * 0.25;
            if t.at != at { t.tick = 0; }
            if i.back { self.trophies = None; }
            return Choice::Stay;
        }
        if let Some(p) = &mut self.picker {
            let save = p.save;
            return match p.update(i, &self.slots) {
                None => Choice::Stay,
                Some(None) => { self.picker = None; Choice::Stay }
                Some(Some(k)) => if save { Choice::Save(k) } else { Choice::Load(k) },
            };
        }
        if i.back { return Choice::Resume; }
        let (at, over) = (self.at, (0..8).find(|&k| i.over(Self::line(k))));
        if let Some(k) = over { self.at = k; }
        self.sure &= self.at == at;
        if i.ok || i.click && over.is_some() {
            match self.at {
                0 => return Choice::Resume,
                1 | 2 => { self.picker = Some(Picker::new(self.at == 1, self.slot)); return Choice::Stay; }
                3 => { if !book.list.is_empty() { self.trophies = Some(Trophies { at: 0, tick: 0, open: 0, glide: 0.0 }); } }
                4 => { self.codes = Some(Codes { at: 0, new: None, wrong: false }); return Choice::Stay; }
                5 => self.settings = Some(Settings::new(true)),
                // What was not saved is lost: twice.
                6 => { if self.sure { return Choice::Reset; } self.sure = true; return Choice::Stay; }
                _ => return Choice::Quit,
            }
        }
        self.at = step(self.at, 8, i);
        if self.at != at { self.sure = false; }
        Choice::Stay
    }
    /// Pictures to look for: the badges on the screen and just below.
    pub fn wanted(&self, book: &Book) -> Vec<String> {
        let Some(t) = &self.trophies else { return if self.at == 3 && !book.list.is_empty() { [&book.icon].into_iter().chain(Self::next(book).map(|t| &t.badge)).cloned().collect() } else { vec![] } };
        let from = first(t.at, book.list.len(), Trophies::WIDE) * Trophies::WIDE;
        [&book.icon].into_iter().chain(book.list.iter().skip(from).take(4 * Trophies::WIDE).map(|t| &t.badge)).cloned().collect()
    }
    /// Achievements shown beside the menu: those still to win first.
    fn next(book: &Book) -> impl Iterator<Item = &crate::ra::Trophy> { book.list.iter().filter(|t| !t.got).chain(book.list.iter().filter(|t| t.got)).take(10) }
    /// Whether the filters are being chosen: the game is shown through them.
    pub fn looks(&self) -> bool { self.settings.as_ref().is_some_and(|p| p.page == Page::Picture) }
    /// Over the picture of the game, `shape` dots large. `view`: a part of it through the filter, and its width.
    pub fn draw(&self, s: &mut Screen, c: &Config, title: &str, shape: (usize, usize), (book, badges): (&Book, &Pictures), tick: u32, view: Option<&(Vec<u32>, usize)>) {
        if let Some(p) = &self.settings { p.draw(s, c, tick, view); return hints(s, 342, &p.hints(c)); }
        if let Some(p) = &self.codes { p.draw(s, &self.cheats, tick); return hints(s, 342, &p.hints(self.cheats.len())); }
        if let Some(p) = &self.picker { return p.draw(s, &self.slots, shape); }
        if let Some(t) = &self.trophies { return t.draw(s, book, badges); }
        let (enter, resume) = (tr("ENTREE", "ENTER"), tr("REPRENDRE LE JEU", "BACK TO THE GAME"));
        let on = cheats::pokes(&self.cheats).len();
        let quit = if self.from_launcher { tr("RETOUR AU LANCEUR", "BACK TO THE LAUNCHER") } else { tr("QUITTER", "QUIT") };
        let names = [tr("REPRENDRE", "RESUME"), tr("SAUVER L'ETAT", "SAVE STATE"), tr("CHARGER L'ETAT", "LOAD STATE"), tr("SUCCES", "ACHIEVEMENTS"), tr("CODES DE TRICHE", "CHEAT CODES"), tr("REGLAGES", "SETTINGS"), if self.sure { tr("RECOMMENCER ?", "RESTART?") } else { tr("RECOMMENCER", "RESTART") }, quit];
        // Both sides slide in.
        let away = ((1.0 - slow(self.open + 1, 12)) * 280.0) as i32;
        let x = -away;
        round(s, 16 + x, 14, 246, 318, 10, EDGE);
        round(s, 17 + x, 15, 244, 316, 9, PANEL);
        text(s, 30 + x, 26, &fitted(title, 27, Some(tick)), GOLD);
        rect(s, 28 + x, 42, 222, 1, COLOR);
        let [lx, ly, lw, lh] = Self::line(0);
        round(s, lx + x, ly + (self.glide * 33.0).round() as i32, lw, lh, 7, COLOR);
        for (k, name) in names.iter().enumerate() {
            let (y, c) = (Self::line(k)[1], if k == self.at { WHITE } else { PALE });
            letter(s, PW, (lx + 9 + x) * D, (y + 8) * D, ICONS[k], c, 3);
            text(s, lx + 30 + x, y + 10, name, c);
        }
        // Beside the menu: what the line is about.
        let x = 278 + away;
        round(s, x, 14, 346, 318, 10, EDGE);
        round(s, x + 1, 15, 344, 316, 9, PANEL);
        text(s, x + 14, 26, names[self.at], WHITE);
        rect(s, x + 12, 42, 322, 1, EDGE);
        let say = |s: &mut Screen, y: i32, t: &str, c: u32| for (k, l) in wrapped(t, 40).iter().enumerate() { text(s, x + 14, y + k as i32 * 13, l, c); };
        let pairs = |s: &mut Screen, y: i32, l: &[(&str, String)]| for (k, (a, b)) in l.iter().enumerate() { let y = y + k as i32 * 19; text(s, x + 14, y, a, PALE); text(s, x + 332 - b.chars().count() as i32 * 8, y, b, GOLD); };
        let key = match self.at {
            0 => {
                // The names of the keys of the first player.
                let l = [(tr("BOUTON 1", "BUTTON 1"), own_key(c, 4)), (tr("BOUTON 2", "BUTTON 2"), own_key(c, 5)), ("PAUSE", own_key(c, 12))];
                pairs(s, 54, &l);
                let l: Vec<_> = help().iter().skip(1).map(|l| (l.0, l.1.to_string())).collect();
                rect(s, x + 12, 112, 322, 1, EDGE);
                pairs(s, 122, &l);
                resume
            }
            1 | 2 => {
                for (k, slot) in self.slots.iter().enumerate() {
                    let (px, py, w, h) = (x + 14 + (k % 3) as i32 * 108, 56 + (k / 3) as i32 * 108, 102, 77);
                    let on = k == self.slot;
                    rect(s, px - 2, py - 2, w + 4, h + 4, if on { CARD[k] } else { EDGE });
                    match slot {
                        Some(l) => { paste(s, PW, [px, py, w, h].map(|v| v * D), &l.shot, l.wide); middle(s, px + w / 2, py + h + 7, &ago(l.age), if on { WHITE } else { GREY }); }
                        None => { rect(s, px, py, w, h, BLACK); middle(s, px + w / 2, py + h / 2 - 4, tr("VIDE", "EMPTY"), GREY); }
                    }
                    rect(s, px, py, 14, 14, CARD[k]);
                    glyph(s, px + 3, py + 3, b'1' + k as u8, BLACK, 1);
                }
                say(s, 280, if self.at == 1 { tr("GARDE LA PARTIE COMME ELLE EST, POUR Y REVENIR QUAND TU VEUX. EN JEU: F5.", "KEEPS THE GAME AS IT IS, TO COME BACK TO IT ANY TIME. IN GAME: F5.") } else { tr("REVIENT A UN MOMENT SAUVE. EN JEU, F7 REPREND LE CADRE EN COULEUR.", "GOES BACK TO A SAVED MOMENT. IN GAME, F7 TAKES THE COLOURED FRAME.") }, PALE);
                tr("CHOISIR", "CHOOSE")
            }
            3 if book.list.is_empty() => {
                say(s, 56, if c.token.is_empty() { tr("CONNECTE UN COMPTE RETROACHIEVEMENTS DANS LES REGLAGES POUR GAGNER DES SUCCES EN JOUANT.", "CONNECT A RETROACHIEVEMENTS ACCOUNT IN THE SETTINGS TO WIN ACHIEVEMENTS AS YOU PLAY.") } else { tr("AUCUN SUCCES POUR CE JEU.", "NO ACHIEVEMENTS FOR THIS GAME.") }, PALE);
                ""
            }
            3 => {
                let (got, all) = (book.got(), book.list.len());
                text(s, x + 14, 56, &trf!("{got} SUR {all} GAGNES", "{got} OF {all} WON"), GOLD);
                round(s, x + 14, 72, 318, 8, 4, EDGE);
                if got > 0 { round(s, x + 14, 72, (318 * got as i32 / all as i32).max(8), 8, 4, GOLD); }
                for (k, t) in Self::next(book).enumerate() {
                    let (px, py) = (x + 14 + (k % 5) as i32 * 65, 98 + (k / 5) as i32 * 66);
                    rect(s, px - 1, py - 1, 58, 58, if t.got { GOLD } else { EDGE });
                    match badges.get(&t.badge).and_then(|p| p.as_ref()) { Some((w, d)) => { paste(s, PW, [px, py, 56, 56].map(|v| v * D), d, *w); if !t.got { shade(s, [px, py, 56, 56].map(|v| v * D), 120); } } None => { rect(s, px, py, 56, 56, BLACK); letter(s, PW, (px + 16) * D, (py + 16) * D, STAR, if t.got { GOLD } else { EDGE }, 6); } }
                }
                if let Some(t) = Self::next(book).next().filter(|t| !t.got) { text(s, x + 14, 244, tr("LE PROCHAIN", "NEXT ONE"), GREY); say(s, 260, &fitted(&t.title, 40, Some(tick)), WHITE); for (k, l) in wrapped(&t.text, 40).iter().take(3).enumerate() { text(s, x + 14, 276 + k as i32 * 13, l, PALE); } }
                tr("TOUT VOIR", "SEE ALL")
            }
            4 => {
                if self.cheats.is_empty() { say(s, 56, tr("AUCUN CODE POUR CE JEU. GAME GENIE, ACTION REPLAY, OU ADRESSE ET VALEUR.", "NO CODE FOR THIS GAME. GAME GENIE, ACTION REPLAY, OR ADDRESS AND VALUE."), PALE); }
                else { text(s, x + 14, 56, &trf!("{on} SUR {} EN MARCHE", "{on} OF {} ON", self.cheats.len()), GOLD); }
                for (k, l) in self.cheats.iter().take(12).enumerate() {
                    let y = 78 + k as i32 * 19;
                    round(s, x + 14, y, 8, 8, 4, if l.on && cheats::decode(&l.code).is_some() { 0x4FB860 } else { GREY });
                    text(s, x + 30, y, &fitted(if l.name.is_empty() { &l.code } else { &l.name }, 37, None), if l.on { WHITE } else { GREY });
                }
                tr("OUVRIR", "OPEN")
            }
            5 => {
                let yes = |b: bool| if b { tr("OUI", "YES") } else { tr("NON", "NO") }.to_string();
                pairs(s, 56, &[("VOLUME", format!("{} %", c.volume as u32 * 10)), (Filter.name(), Filter.value(c)), (Mist.name(), yes(c.mist)), (Sync.name(), yes(c.sync)), (Fm.name(), yes(c.fm)), (Boost.name(), Boost.value(c)), (Rate.name(), Rate.value(c)), (Place.name(), Place.value(c)), (Ahead.name(), Ahead.value(c)), (Own.name(), yes(c.own == Some(true)))]);
                say(s, 266, tr("AVEC LES REGLAGES PROPRES, CE QUE TU CHANGES ICI NE TOUCHE PAS LES AUTRES JEUX.", "WITH ITS OWN SETTINGS, WHAT YOU CHANGE HERE LEAVES THE OTHER GAMES ALONE."), PALE);
                tr("OUVRIR", "OPEN")
            }
            6 => {
                say(s, 56, tr("LE JEU REPART DU DEBUT, COMME SI LA CONSOLE ETAIT ETEINTE PUIS RALLUMEE. LES ETATS SAUVES RESTENT.", "THE GAME STARTS FROM THE BEGINNING, AS IF THE CONSOLE WAS TURNED OFF AND ON. SAVED STATES STAY."), PALE);
                if self.sure { say(s, 124, tr("ENTREE ENCORE UNE FOIS POUR RECOMMENCER.", "ENTER ONCE MORE TO RESTART."), GOLD); }
                tr("RECOMMENCER", "RESTART")
            }
            _ => {
                say(s, 56, tr("APRES DIX SECONDES DE JEU, LA PARTIE EST GARDEE COMME ELLE EST. DANS LE LANCEUR, REPRENDRE LA PARTIE Y REVIENT.", "AFTER TEN SECONDS OF PLAY, THE GAME IS KEPT AS IT IS. IN THE LAUNCHER, RESUME THE GAME COMES BACK TO IT."), PALE);
                tr("QUITTER", "QUIT")
            }
        };
        let mut l = vec![(tr("HAUT BAS", "UP DOWN"), tr("CHOISIR", "CHOOSE"))];
        if self.at > 0 && !key.is_empty() { l.push((enter, key)); }
        l.push(("F1", resume));
        hints(s, 342, &l);
    }
}

/// A television and the console under it, drawn around the place of the picture, which is returned. `on`: its light.
fn television(s: &mut Screen, on: bool) -> (usize, usize, usize, usize) {
    round(s, 322, 56, 306, 206, 12, 0x15161C);
    round(s, 322, 56, 306, 203, 12, 0x34363F);
    round(s, 332, 64, 286, 184, 8, 0x0C0D11);
    for k in 0..6 { rect(s, 340 + k * 6, 251, 3, 4, 0x15161C); }
    rect(s, 606, 251, 5, 4, if on { 0x60F060 } else { 0x15161C });
    for x in [360, 566] { rect(s, x, 262, 24, 5, 0x15161C); }
    // The console: black, a red line, its slot, two sockets and its light.
    round(s, 346, 276, 258, 34, 6, 0x0E0F13);
    round(s, 346, 273, 258, 33, 6, 0x24252C);
    round(s, 420, 268, 110, 9, 3, 0x0E0F13);
    rect(s, 346, 288, 258, 2, COLOR);
    for (k, c) in "SEGAMARK3NATIVE".chars().enumerate() { glyph(s, 356 + k as i32 * 8, 294, c as u8, WHITE, 1); }
    for x in [556, 576] { round(s, x, 293, 14, 9, 3, 0x0E0F13); }
    rect(s, 542, 295, 5, 4, if on { COLOR } else { 0x0E0F13 });
    (339, 68, 272, 178)
}

pub struct Game {
    pub entry: Entry,
    /// Has a saved state: only known for the selected game.
    pub state: bool,
}
#[derive(Clone, Copy)]
enum Action { Play, Resume, Star, Mods }

/// Where the line `n` of a game is.
fn action(n: usize) -> [i32; 4] { [280, 152 + n as i32 * 25, 236, 21] }
enum View { List, Actions(usize), Settings(Settings),
    /// An empty page: the answer is awaited. `sure`: asks before it deletes. `read`: lines already read of the description. `past`: pages to go back to.
    Mods { page: Mods, at: usize, sure: bool, read: usize, past: Vec<(Mods, usize)> }, Folder { path: PathBuf, list: Vec<String>, at: usize } }
/// `Play`: from its saved state or not.
#[derive(PartialEq, Debug)]
pub enum Order { Nothing, Play(Entry, bool), Ask(Entry, Ask), Rescan, Quit }

/// Where each tab is, and its width.
fn tab_places(counts: [usize; 3]) -> [(i32, i32, String); 3] {
    let mut x = 8;
    std::array::from_fn(|k| { let t = format!("{} {}", tabs()[k].0, counts[k]); let w = t.len() as i32 * 8 + 10; x += w + 3; (x - w - 3, w, t) })
}
fn tabs() -> [(&'static str, u32); 3] { [(tr("TOUS", "ALL"), PALE), (tr("FAVORIS", "FAVORITES"), GOLD), (tr("RECENTS", "RECENT"), 0x35B8C8)] }
/// Covers side by side, then pictures of mods.
const COLUMNS: usize = 3;
const MODS: usize = 5;
/// Lines of a description seen at once, and letters on each.
const LINES: usize = 11;
const WIDE: usize = 44;
fn described(page: &Mods, at: usize) -> Vec<String> { let t = page.list.get(at).map(|i| i.about.as_str()).filter(|t| !t.is_empty()).unwrap_or(&page.about); t.lines().flat_map(|l| wrapped(l, WIDE)).collect() }
fn mods_top(at: usize, n: usize) -> usize { at.saturating_sub(3).min(n.saturating_sub(7)) }
fn waiting(page: Mods, past: Vec<(Mods, usize)>) -> View { View::Mods { page, at: 0, sure: false, read: 0, past } }
/// Colours of a few places of a picture, for the background: 4 across, 3 down.
type Mood = [[f32; 3]; 12];
fn mood(p: Option<&(usize, Vec<u32>)>, color: u32) -> Mood {
    std::array::from_fn(|k| {
        let mut sum = [0.0; 3];
        for n in 0..64 {
            let c = p.map_or(color, |(w, d)| { let h = d.len() / w; d[((k / 4 * 8 + n / 8) * h / 24) * w + (k % 4 * 8 + n % 8) * w / 32] });
            for (q, s) in sum.iter_mut().enumerate() { *s += (c >> (16 - q * 8) & 255) as f32; }
        }
        // Without a cover, the light comes from the top.
        let light = if p.is_some() { 0.42 } else { [0.34, 0.2, 0.1][k / 4] } / 64.0;
        sum.map(|s| s * light + 9.0)
    })
}
/// The background, from one row of dots to another.
fn wash(s: &mut Screen, m: &Mood, from: usize, to: usize) {
    let between = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] { std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t) };
    // By squares of 4 dots: no one sees them.
    for (y, rows) in s[from * PW..to * PW].chunks_mut(PW * 4).enumerate() {
        let v = ((from + y * 4) as f32 / PH as f32 * 3.0 - 0.5).clamp(0.0, 2.0);
        let j = (v as usize).min(1);
        let line: [[f32; 3]; 4] = std::array::from_fn(|i| between(m[j * 4 + i], m[j * 4 + 4 + i], v - j as f32));
        let (first, rest) = rows.split_at_mut(PW);
        for (x, o) in first.chunks_mut(4).enumerate() {
            let u = (x as f32 * 16.0 / PW as f32 - 0.5).clamp(0.0, 3.0);
            let i = (u as usize).min(2);
            let c = between(line[i], line[i + 1], u - i as f32);
            o.fill((c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32);
        }
        for r in rest.chunks_mut(PW) { r.copy_from_slice(first); }
    }
}
/// Words on lines of `n` letters at most.
fn wrapped(t: &str, n: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in t.split_whitespace() {
        match out.last_mut() { Some(l) if l.chars().count() + 1 + w.chars().count() <= n => { l.push(' '); l.push_str(w); } _ => out.push(w.chars().take(n).collect()) }
    }
    out
}
/// A game without a cover: its cartridge, in dots.
fn cartridge(s: &mut Screen, [x, y, w, h]: [i32; 4], name: &str) {
    let cw = w * 9 / 10;
    let x = x + (w - cw) / 2;
    curved(s, [x, y, cw, h], 10, 0x24252C);
    for k in 0..4 { fill(s, PW, x + cw / 4, y + 5 + k * 4, cw / 2, 2, 0x4A4C58); }
    let (lx, ly, lw, lh) = (x + 10, y + 24, cw - 20, h - 36);
    // Too small to be read while it comes.
    if lh < 32 || lw < 32 { return; }
    curved(s, [lx, ly, lw, lh], 6, 0xF0EEE6);
    // The squares of the boxes of that time.
    for k in (12..lw - 2).step_by(12) { fill(s, PW, lx + k, ly + 2, 1, lh - 4, 0xD4D6DC); }
    for k in (12..lh - 2).step_by(12) { fill(s, PW, lx + 2, ly + k, lw - 4, 1, 0xD4D6DC); }
    fill(s, PW, lx, ly + 6, lw, 5, COLOR);
    let lines = wrapped(name.split(" (").next().unwrap_or(name), (lw as usize / 16).max(1));
    let n = lines.len().min((lh as usize - 14) / 18);
    let top = ly + 12 + (lh - 14 - n as i32 * 18) / 2;
    for (k, l) in lines.iter().take(n).enumerate() {
        let left = lx + (lw - l.chars().count() as i32 * 16) / 2;
        for (i, c) in l.chars().enumerate() { letter(s, PW, left + i as i32 * 16, top + k as i32 * 18, fold(c), 0x20222C, 2); }
    }
}
/// A picture as large as its place allows, over its shadow, in dots.
fn framed(s: &mut Screen, [x, y, w, h]: [i32; 4], (pw, d): &(usize, Vec<u32>), edge: Option<u32>) {
    let (pw, ph) = (*pw as i32, (d.len() / pw) as i32);
    let (fw, fh) = if pw * h > ph * w { (w, (ph * w / pw).max(1)) } else { ((pw * h / ph).max(1), h) };
    let (x, y) = (x + (w - fw) / 2, y + (h - fh) / 2);
    shade(s, [x + 5, y + 6, fw, fh], 120);
    if let Some(c) = edge { fill(s, PW, x - 4, y - 4, fw + 8, fh + 8, c); }
    paste(s, PW, [x, y, fw, fh], d, pw as usize);
}

pub struct Launcher {
    pub cfg: Config, pub games: Vec<Game>,
    /// Folder of the mods.
    pub mods: PathBuf,
    /// Games of the current tab that match the search.
    shown: Vec<usize>, at: usize, tab: usize, search: String,
    view: View, pub status: String, pub tick: u32,
    /// Ticks since the selection last moved.
    pub still: u32,
    /// Pictures since the tab, or the page of mods, was opened.
    open: u32,
    /// First rows shown, games then mods, on their way.
    slide: f32, turn: f32,
    mood: Mood,
}
/// Moves among `n` things on lines of `wide`.
fn walk(at: usize, n: usize, wide: usize, i: &Input) -> usize {
    let last = n.saturating_sub(1);
    if i.right { (at + 1).min(last) } else if i.left { at.saturating_sub(1) }
    else if i.down { if at + wide <= last { at + wide } else if at / wide < last / wide { last } else { at } }
    else if i.up { if at >= wide { at - wide } else { at } } else { at }
}
/// First line to show for the selected one to be in the middle of three.
fn first(at: usize, n: usize, wide: usize) -> usize { (at / wide).saturating_sub(1).min(n.div_ceil(wide).saturating_sub(3)) }

/// Folders seen at once, where they are, and the first one.
const FOLDERS: usize = 14;
fn folder_list(n: usize) -> List { List::new(n.min(FOLDERS), 1, false) }
fn folder_top(at: usize, n: usize) -> usize { at.saturating_sub(6).min(n.saturating_sub(FOLDERS)) }
fn folders(p: &Path) -> Vec<String> {
    // Without a parent: the drives.
    if p.as_os_str().is_empty() { return ('A'..='Z').map(|d| format!("{d}:\\")).filter(|d| Path::new(d).is_dir()).collect(); }
    let mut l: Vec<String> = std::fs::read_dir(p).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into()).collect();
    l.sort_by_key(|n| n.to_lowercase());
    l.insert(0, "..".into());
    l.insert(0, tr("CHOISIR CE DOSSIER", "CHOOSE THIS FOLDER").into());
    l
}

impl Launcher {
    pub fn new(cfg: Config, games: Vec<Game>) -> Launcher {
        let mut l = Launcher { cfg, games, mods: PathBuf::new(), shown: vec![], at: 0, tab: 0, search: String::new(), view: View::List, status: String::new(), tick: 0, still: 0, open: 0, slide: 0.0, turn: 0.0, mood: mood(None, 0) };
        l.filter();
        if l.games.is_empty() { l.browse(); }
        l
    }
    fn browse(&mut self) {
        let path = if self.cfg.dir.is_dir() { self.cfg.dir.clone() } else { PathBuf::new() };
        self.view = View::Folder { list: folders(&path), path, at: 0 };
    }
    pub fn filter(&mut self) {
        let words: Vec<String> = self.search.to_lowercase().split_whitespace().map(String::from).collect();
        let keep = |g: &Game| {
            let name = g.entry.name.to_lowercase();
            words.iter().all(|w| name.contains(w)) && match self.tab { 0 => true, 1 => self.cfg.favorites.contains(&g.entry.id()), _ => self.cfg.recents.contains(&g.entry.id()) }
        };
        self.shown = (0..self.games.len()).filter(|&i| keep(&self.games[i])).collect();
        if self.tab == 2 { let r = &self.cfg.recents; let g = &self.games; self.shown.sort_by_cached_key(|&i| { let id = g[i].entry.id(); r.iter().position(|n| *n == id) }); }
        self.at = self.at.min(self.shown.len().saturating_sub(1));
        self.still = 0;
    }
    pub fn selected(&self) -> Option<&Game> { self.shown.get(self.at).map(|&i| &self.games[i]) }
    pub fn selected_mut(&mut self) -> Option<&mut Game> { self.shown.get(self.at).map(|&i| &mut self.games[i]) }
    /// What can be done with a game.
    fn actions(&self, g: &Game) -> Vec<(Action, &'static str)> {
        let mut l = vec![(Action::Play, tr("JOUER", "PLAY"))];
        if g.state { l.push((Action::Resume, tr("REPRENDRE LA PARTIE", "RESUME THE GAME"))); }
        l.push((Action::Star, if self.cfg.favorites.contains(&g.entry.id()) { tr("RETIRER DES FAVORIS", "REMOVE FROM FAVORITES") } else { tr("AJOUTER AUX FAVORIS", "ADD TO FAVORITES") }));
        l.push((Action::Mods, "MODS..."));
        l
    }
    /// What GameBanana or the disk answered, unless the player went on to something else.
    pub fn found(&mut self, r: Result<Mods, String>) {
        let View::Mods { page, at, past, .. } = &mut self.view else { return };
        if !page.list.is_empty() { return; }
        (self.turn, self.open) = (0.0, 0);
        match r {
            Ok(p) => (*page, *at) = (p, 0),
            Err(why) => { self.status = why; match past.pop() { Some(p) => (*page, *at) = p, None => self.view = View::List } }
        }
    }
    fn played(&mut self, id: String) {
        self.cfg.recents.retain(|n| *n != id);
        self.cfg.recents.insert(0, id);
        self.cfg.recents.truncate(30);
    }
    /// Pictures to look for, those on the screen and just below, once the player stops there.
    pub fn wanted(&self) -> Vec<String> {
        if let View::Mods { page, at, .. } = &self.view {
            let (from, n) = if page.gallery { (first(*at, page.list.len(), MODS) * MODS, 4 * MODS) } else { (at.saturating_sub(1), 3) };
            return page.list.iter().skip(from).take(n).map(|i| &i.picture).chain([&page.picture]).filter(|p| !p.is_empty()).cloned().collect();
        }
        if !self.cfg.covers || self.still < 8 { return vec![]; }
        self.shown.iter().skip(first(self.at, self.shown.len(), COLUMNS) * COLUMNS).take(4 * COLUMNS).map(|&g| self.cover(&self.games[g])).collect()
    }
    fn counts(&self) -> [usize; 3] { let has = |l: &[String]| self.games.iter().filter(|g| l.contains(&g.entry.id())).count(); [self.games.len(), has(&self.cfg.favorites), has(&self.cfg.recents)] }
    fn cover(&self, g: &Game) -> String { format!("0/{}", g.entry.name) }

    pub fn update(&mut self, i: &Input) -> Order {
        self.tick = self.tick.wrapping_add(1);
        self.still = self.still.saturating_add(1);
        self.open = self.open.saturating_add(1);
        self.slide += (first(self.at, self.shown.len(), COLUMNS) as f32 - self.slide) * 0.25;
        if let View::Mods { page, at, .. } = &self.view { self.turn += (first(*at, page.list.len(), MODS) as f32 - self.turn) * 0.25; }
        // The right button goes back, but never leaves the program.
        let i = &Input { back: i.back || i.away && !matches!(self.view, View::List), menu: i.menu || i.toggle && matches!(self.view, View::List), ..i.clone() };
        match &mut self.view {
            View::Settings(p) => {
                if i.toggle { self.view = View::List; return Order::Nothing; }
                if p.update(i, &mut self.cfg) { self.view = View::List; } else if p.folder { self.browse(); }
            }
            View::Folder { path, list, at } => {
                let n = list.len();
                if i.back { self.view = View::List; if self.games.is_empty() { return Order::Quit; } return Order::Nothing; }
                let click = folder_list(n).mouse(i, at, folder_top(*at, n), n > FOLDERS);
                let i = &Input { ok: i.ok || click, ..i.clone() };
                if i.page_down { *at = (*at + 10).min(n.saturating_sub(1)); } else if i.page_up { *at = at.saturating_sub(10); } else { *at = step(*at, n, i); }
                if i.ok && n > 0 {
                    let drives = path.as_os_str().is_empty();
                    match (*at, drives) {
                        (0, false) => { self.cfg.dir = path.clone(); self.view = View::List; return Order::Rescan; }
                        (1, false) => *path = path.parent().map(PathBuf::from).unwrap_or_default(),
                        _ => *path = path.join(&list[*at]),
                    }
                    *list = folders(path);
                    *at = 0;
                }
            }
            View::Mods { page, at, sure, read, past } => {
                let n = page.list.len();
                if *sure {
                    if i.back { *sure = false; }
                    if !i.ok { return Order::Nothing; }
                    let Some((entry, item)) = self.shown.get(self.at).map(|&g| self.games[g].entry.clone()).zip(page.list.get(*at)) else { self.view = View::List; return Order::Nothing };
                    let ask = match &item.pick { Pick::Play(p) => Ask::Delete(p.clone(), false), Pick::Delete(p) => Ask::Delete(p.clone(), true), Pick::Ask(_) => { *sure = false; return Order::Nothing } };
                    self.view = waiting(Mods::default(), vec![]);
                    return Order::Ask(entry, ask);
                }
                if i.back {
                    match past.pop() { Some(p) => { (*page, *at) = p; (*read, self.turn, self.open, self.still) = (0, first(*at, page.list.len(), MODS) as f32, 0, 0); } None => self.view = View::List }
                    return Order::Nothing;
                }
                let Some(item) = page.list.get(*at).cloned() else { return Order::Nothing };
                let ours = match &item.pick { Pick::Play(p) => p.starts_with(&self.mods), Pick::Delete(_) => true, Pick::Ask(_) => false };
                if (i.erase || i.menu || i.key == Some(0x2E)) && !matches!(item.pick, Pick::Ask(_)) || i.ok && matches!(item.pick, Pick::Delete(_)) {
                    if ours { *sure = true; } else { self.status = tr("CE MOD EST A COTE DU JEU: SEULS CEUX DU PROGRAMME SONT SUPPRIMES ICI", "THIS MOD IS BESIDE THE GAME: ONLY THOSE OF THE PROGRAM ARE DELETED HERE").into(); }
                    return Order::Nothing;
                }
                if i.ok {
                    self.status.clear();
                    let Some(mut entry) = self.shown.get(self.at).map(|&g| self.games[g].entry.clone()) else { self.view = View::List; return Order::Nothing };
                    match item.pick {
                        Pick::Play(patch) => { self.view = View::List; self.played(entry.id()); entry.patch = Some(patch); return Order::Play(entry, false); }
                        Pick::Ask(ask) => {
                            let next = Mods { picture: if item.picture.is_empty() { page.picture.clone() } else { item.picture }, title: item.name, ..Mods::default() };
                            let mut past = std::mem::take(past);
                            // What is installed or deleted changes the pages before.
                            if matches!(ask, Ask::Install { .. }) { past.clear(); } else { past.push((std::mem::take(page), *at)); }
                            self.view = waiting(next, past);
                            return Order::Ask(entry, ask);
                        }
                        Pick::Delete(_) => return Order::Nothing,
                    }
                }
                let last = *at;
                if i.click {
                    let from = if page.gallery { self.turn.round() as usize * MODS } else { mods_top(*at, n) };
                    let place = |k: usize| if page.gallery { [14 + (k % MODS) as i32 * 124, 56 + (k / MODS) as i32 * 92, 116, 88] } else { [8, 210 + k as i32 * 16, W as i32 - 16, 16] };
                    if let Some(k) = (0..if page.gallery { 3 * MODS } else { 7 }).find(|&k| from + k < n && i.over(place(k))) {
                        // The chosen one opens, another is chosen.
                        if from + k == *at { return self.update(&Input { ok: true, ..Default::default() }); }
                        *at = from + k;
                    }
                }
                // The description turns its pages where the gallery turns its own.
                *at = if !page.gallery { let long = described(page, *at).len(); if i.page_down && *read + LINES < long { *read += LINES; } else if i.page_up { *read = read.saturating_sub(LINES); } step(*at, n, i) }
                    else if i.page_down { (*at + 3 * MODS).min(n - 1) } else if i.page_up { at.saturating_sub(3 * MODS) } else { walk(*at, n, MODS, i) };
                if *at != last { (self.still, *read) = (0, 0); self.status.clear(); }
            }
            View::Actions(k) => {
                let mut k = *k;
                let Some(g) = self.selected() else { self.view = View::List; return Order::Nothing };
                let list = self.actions(g);
                let (id, entry) = (g.entry.id(), g.entry.clone());
                let over = (0..list.len()).find(|&n| i.over(action(n)));
                if let Some(n) = over { k = n; }
                let i = &Input { ok: i.ok || i.click && over.is_some(), ..i.clone() };
                self.view = if i.back || i.ok { View::List } else { View::Actions(step(k, list.len(), i)) };
                if i.ok {
                    let action = list[k.min(list.len() - 1)].0;
                    match action {
                        Action::Play | Action::Resume => {
                            self.played(id);
                            return Order::Play(entry, matches!(action, Action::Resume));
                        }
                        Action::Mods => self.view = View::Mods { page: mods::local(&entry, &self.mods), at: 0, sure: false, read: 0, past: vec![] },
                        Action::Star => {
                            if self.cfg.favorites.contains(&id) { self.cfg.favorites.retain(|n| *n != id); } else { self.cfg.favorites.push(id); }
                            self.filter();
                        }
                    }
                }
            }
            View::List => {
                let (at, tab) = (self.at, self.tab);
                let last = self.shown.len().saturating_sub(1);
                if i.menu { self.view = View::Settings(Settings::new(false)); return Order::Nothing; }
                if i.back { if self.search.is_empty() { return Order::Quit; } self.search.clear(); self.filter(); }
                if i.erase { self.search.pop(); self.filter(); }
                if !i.text.is_empty() { self.search += &i.text; self.at = 0; self.filter(); }
                if i.page_down { self.tab = (self.tab + 1) % tabs().len(); } else if i.page_up { self.tab = (self.tab + tabs().len() - 1) % tabs().len(); }
                if let Some(k) = tab_places(self.counts()).iter().position(|t| i.click && i.over([t.0, 34, t.1, 20])) { self.tab = k; }
                if self.tab != tab { (self.at, self.slide, self.open) = (0, 0.0, 0); self.filter(); return Order::Nothing; }
                self.at = walk(self.at, last + 1, COLUMNS, i);
                if self.at != at { self.still = 0; }
                // The first click chooses a game, the second opens it; the television opens the chosen one.
                let mut open = i.ok || i.click && i.over([322, 56, 306, 254]);
                if i.click {
                    let from = self.slide.round() as usize * COLUMNS;
                    if let Some(k) = (0..3 * COLUMNS).find(|&k| from + k <= last && i.over([10 + (k % COLUMNS) as i32 * 99, 62 + (k / COLUMNS) as i32 * 89, 92, 82])) {
                        if from + k == at { open = true; } else { (self.at, self.still) = (from + k, 0); }
                    }
                }
                if open && !self.shown.is_empty() { self.status.clear(); self.view = View::Actions(0); }
            }
        }
        Order::Nothing
    }

    /// `preview`: the selected game being played, or why it cannot be. `art`: covers and pictures of the mods, by name.
    pub fn draw(&mut self, s: &mut Screen, preview: Result<&Source, &str>, art: &Pictures) {
        let w = W as i32;
        let picture = |name: &str| art.get(name).and_then(|p| p.as_ref());
        let color = COLOR;
        // The room takes the colours of the game.
        let cover = self.selected().and_then(|g| picture(&self.cover(g)));
        for (m, to) in self.mood.iter_mut().flatten().zip(mood(cover, color).iter().flatten()) { *m += (to - *m) * 0.08; }
        wash(s, &self.mood, 0, PH);
        // The selected one last: it covers its neighbours.
        let from = self.slide.floor() as usize * COLUMNS;
        let near = |k: &usize| *k != self.at;
        for k in (from..(from + 4 * COLUMNS).min(self.shown.len())).filter(near).chain((!self.shown.is_empty()).then_some(self.at)) {
            let g = &self.games[self.shown[k]];
            let on = k == self.at;
            let (cx, cy) = ((8 + (k % COLUMNS) as i32 * 99 + 48) * D, 60 * D + (((k / COLUMNS) as f32 - self.slide) * 89.0 * D as f32) as i32 + 43 * D);
            let grow = if on { 1.0 + 0.13 * slow(self.still, 12) } else { 1.0 } * if matches!(self.view, View::List) { pop(self.open, k.saturating_sub(from)) } else { 1.0 };
            let (tw, th) = ((92.0 * D as f32 * grow) as i32, (82.0 * D as f32 * grow) as i32);
            if th < 24 { continue; }
            let place = [cx - tw / 2, cy - th / 2, tw, th];
            // Its edge breathes.
            let edge = on.then(|| blend(color, WHITE, (64.0 + 64.0 * (self.tick as f32 * 0.08).sin()) as u32));
            match picture(&self.cover(g)) {
                Some(p) => { framed(s, place, p, edge); }
                None => {
                    if let Some(c) = edge { let cw = tw * 9 / 10; curved(s, [cx - cw / 2 - 4, cy - th / 2 - 4, cw + 8, th + 8], 13, c); }
                    cartridge(s, place, &g.entry.name);
                }
            }
            if self.cfg.favorites.contains(&g.entry.id()) { curved(s, [cx + tw / 2 - 26, cy - th / 2 - 2, 26, 26], 13, BLACK); letter(s, PW, cx + tw / 2 - 21, cy - th / 2 + 3, STAR, GOLD, 2); }
        }
        if self.shown.is_empty() { middle(s, 155, 180, tr("AUCUN JEU ICI", "NO GAMES HERE"), PALE); }
        // Where the list is.
        let lines = self.shown.len().div_ceil(COLUMNS);
        if lines > 3 { let h = (270 * 3 / lines as i32).max(10); round(s, 306, 60, 3, 270, 1, BLACK); round(s, 306, 60 + ((270 - h) as f32 * self.slide / (lines - 3) as f32) as i32, 3, h, 1, color); }
        // Covers go under both ends of the screen.
        wash(s, &self.mood, 0, 56 * DOTS);
        shade(s, [0, 0, PW as i32, 30 * D], 150);
        rect(s, 0, 30, w, 1, color);
        for (k, c) in "SEGAMARK3NATIVE".chars().enumerate() { glyph(s, 12 + k as i32 * 17, 8, c as u8, if k < 9 { color } else { WHITE }, 2); }
        if !self.search.is_empty() { let count = trf!("{} JEUX", "{} GAMES", self.shown.len()); text(s, w - 12 - count.len() as i32 * 8, 12, &count, PALE); }
        for (k, (x, width, t)) in tab_places(self.counts()).iter().enumerate() {
            round(s, *x, 37, *width, 14, 7, if k == self.tab { tabs()[k].1 } else { BLACK });
            text(s, x + 5, 40, t, if k == self.tab { BLACK } else { PALE });
        }
        let (px, py, pw, ph) = television(s, preview.is_ok());
        match preview {
            Ok(p) => crate::ui::picture(s, p, (px, py, pw, ph), false),
            Err(why) => {
                rect(s, px as i32, py as i32, pw as i32, ph as i32, BLACK);
                for (k, l) in why.lines().enumerate() { middle(s, (px + pw / 2) as i32, (py + ph / 2) as i32 - 4 + k as i32 * 12, l, GREY); }
            }
        }
        wash(s, &self.mood, 332 * DOTS, PH);
        if let Some(g) = self.selected() {
            text(s, 316, 322, &fitted(&g.entry.name, 39, Some(self.still)), WHITE);
        }
        shade(s, [0, 338 * D, PW as i32, 22 * D], 150);
        let (enter, esc, page_keys) = (tr("ENTREE", "ENTER"), tr("ECHAP", "ESC"), tr("PAGE HAUT/BAS", "PAGE UP/DOWN"));
        let (back, read) = ((esc, tr("RETOUR", "BACK")), (page_keys, tr("LIRE", "READ")));
        let help = match &self.view {
            View::Settings(p) => p.hints(&self.cfg),
            View::Actions(_) => vec![(tr("HAUT BAS", "UP DOWN"), tr("CHOISIR", "CHOOSE")), (enter, tr("VALIDER", "CONFIRM")), back],
            View::Folder { .. } => vec![(enter, tr("OUVRIR", "OPEN")), (page_keys, tr("PLUS VITE", "FASTER")), back],
            View::Mods { sure: true, .. } => vec![(enter, tr("SUPPRIMER", "DELETE")), (esc, tr("GARDER", "KEEP"))],
            View::Mods { page, at, .. } => match page.list.get(*at).map(|i| &i.pick) {
                Some(Pick::Play(_)) => vec![(enter, tr("JOUER", "PLAY")), (tr("SUPPR", "DEL"), tr("SUPPRIMER", "DELETE")), read, back],
                Some(Pick::Delete(_)) => vec![(enter, tr("SUPPRIMER", "DELETE")), read, back],
                _ if page.gallery => vec![(enter, tr("VOIR LE MOD", "VIEW THE MOD")), back],
                _ => vec![(enter, tr("CHOISIR", "CHOOSE")), read, back],
            },
            View::List if !self.search.is_empty() => vec![(enter, tr("JOUER", "PLAY")), (esc, tr("TOUT REVOIR", "SHOW ALL"))],
            View::List => vec![(enter, tr("JOUER", "PLAY")), ("PAGE", tr("ONGLETS", "TABS")), ("F1", tr("REGLAGES", "SETTINGS")), (tr("LETTRES", "LETTERS"), tr("CHERCHER", "SEARCH")), (esc, tr("QUITTER", "QUIT"))],
        };
        if self.status.is_empty() { hints(s, 343, &help); } else { text(s, 12, 346, &fitted(&self.status, 76, Some(self.tick)), GOLD); }
        // What is looked for, over the games.
        if !self.search.is_empty() {
            let t = trf!("CHERCHER: {}{}", "SEARCH: {}{}", fitted(&self.search, 24, None), if self.tick / 20 % 2 == 0 { "_" } else { " " });
            round(s, 8, 318, 296, 16, 7, GOLD);
            round(s, 9, 319, 294, 14, 6, BLACK);
            text(s, 18, 322, &t, WHITE);
        }
        if !matches!(self.view, View::List) { shade(s, [0, 31 * D, PW as i32, 307 * D], 130); }
        match &self.view {
            View::List => {}
            View::Settings(p) => p.draw(s, &self.cfg, self.tick, None),
            View::Actions(k) => {
                let Some(g) = self.selected() else { return };
                let list = self.actions(g);
                let up = (1.0 - slow(self.still, 10)) * 16.0;
                let y = 92 + up as i32;
                panel(s, 110, y, 420, 170, color);
                match cover { Some(p) => framed(s, [124, y + 14, 140, 142].map(|v| v * D), p, None), None => cartridge(s, [130, y + 20, 128, 130].map(|v| v * D), &g.entry.name) }
                for (k, l) in wrapped(&g.entry.name, 29).iter().take(3).enumerate() { text(s, 280, y + 16 + k as i32 * 12, l, WHITE); }
                for (n, (_, l)) in list.iter().enumerate() {
                    let (by, on) = (action(n)[1] + y - 92, n == *k);
                    round(s, 280, by, 236, 21, 6, if on { color } else { EDGE });
                    text(s, 290, by + 7, l, if on { BLACK } else { WHITE });
                }
            }
            View::Mods { page, at, .. } if page.gallery => {
                shade(s, [0, 31 * D, PW as i32, 307 * D], 150);
                let n = page.list.len();
                let from = self.turn.floor() as usize * MODS;
                for k in (from..(from + 4 * MODS).min(n)).filter(|k| k != at).chain([*at]) {
                    let (i, on) = (&page.list[k], k == *at);
                    let grow = if on { slow(self.still, 10) * 8.0 } else { 0.0 } as i32;
                    let (x, y) = ((14 + (k % MODS) as i32 * 124) * D, 56 * D + (((k / MODS) as f32 - self.turn) * 92.0 * D as f32) as i32);
                    let (pw, ph) = { let p = pop(self.open, k.saturating_sub(from)); (((116 * D + 2 * grow) as f32 * p) as i32, ((74 * D + 2 * grow) as f32 * p) as i32) };
                    if ph < 24 { continue; }
                    let place = [x + 58 * D - pw / 2, y + 37 * D - ph / 2, pw, ph];
                    match picture(&i.picture) { Some(p) => framed(s, place, p, on.then_some(GOLD)), None => { if on { curved(s, [place[0] - 4, place[1] - 4, place[2] + 8, place[3] + 8], 12, GOLD); } curved(s, place, 8, PANEL); } }
                    let name = fitted(&i.name, 14, on.then_some(self.still));
                    let (tx, ty) = (x / D + 58 - name.chars().count() as i32 * 4, y / D + 79);
                    text(s, tx, ty, &name, if on { WHITE } else { PALE });
                }
                // Under both ends too.
                rect(s, 0, 31, w, 18, BLACK);
                text(s, 12, 36, &page.title, GOLD);
                let count = trf!("{} SUR {n}", "{} OF {n}", at + 1);
                text(s, w - 12 - count.len() as i32 * 8, 36, &count, PALE);
                rect(s, 0, 328, w, 32, BLACK);
                middle(s, 320, 332, &fitted(&page.list[*at].name, 76, Some(self.still)), WHITE);
                hints(s, 344, &help);
            }
            // The chosen one with its picture and its words, above the list.
            View::Mods { page, at, sure, read, .. } => {
                shade(s, [0, 31 * D, PW as i32, 307 * D], 225);
                let item = page.list.get(*at);
                match item.map(|i| &i.picture).filter(|p| !p.is_empty()).or(Some(&page.picture)).and_then(|p| picture(p)).or(cover) {
                    Some(p) => framed(s, [12, 56, 246, 140].map(|v| v * D), p, None),
                    None => if let Some(g) = self.selected() { cartridge(s, [70, 58, 130, 134].map(|v| v * D), &g.entry.name) },
                }
                let words = described(page, *at);
                text(s, 272, 58, &fitted(item.map_or(&page.title, |i| &i.name), WIDE, Some(self.still)), GOLD);
                for (k, l) in words.iter().skip(*read).take(LINES).enumerate() { text(s, 272, 74 + k as i32 * 11, l, PALE); }
                if words.len() > LINES { round(s, 630, 74, 3, 118, 1, BLACK); let h = (118 * LINES / words.len()).max(8); round(s, 630, 74 + ((118 - h) * read / (words.len() - LINES).max(1)).min(118 - h) as i32, 3, h as i32, 1, color); }
                rect(s, 0, 204, w, 1, EDGE);
                if page.list.is_empty() { text(s, 26, 214, &trf!("UN INSTANT{}", "ONE MOMENT{}", ".".repeat(self.tick as usize / 16 % 4)), WHITE); }
                let from = mods_top(*at, page.list.len());
                for (k, i) in page.list.iter().enumerate().skip(from).take(7) {
                    let (y, on) = (214 + (k - from) as i32 * 16, k == *at);
                    if on { round(s, 8, y - 4, w - 16, 15, 5, EDGE); glyph(s, 14, y, ARROW, GOLD, 1); }
                    text(s, 26, y, &fitted(&i.name, 62, on.then_some(self.still)), if on { WHITE } else { PALE });
                    text(s, w - 16 - i.note.chars().count() as i32 * 8, y, &i.note, if on { GOLD } else { GREY });
                }
                rect(s, 0, 31, w, 18, BLACK);
                text(s, 12, 36, &fitted(&page.title, 66, Some(self.still)), GOLD);
                if page.list.len() > 7 { let count = format!("{}/{}", at + 1, page.list.len()); text(s, w - 12 - count.len() as i32 * 8, 36, &count, PALE); }
                if let (true, Some(i)) = (*sure, item) {
                    shade(s, [0, 31 * D, PW as i32, 307 * D], 150);
                    panel(s, 130, 130, 380, 92, GOLD);
                    middle(s, 320, 144, tr("SUPPRIMER DU DISQUE ?", "DELETE FROM THE DISK?"), GOLD);
                    middle(s, 320, 162, &fitted(&i.name, 44, Some(self.tick)), WHITE);
                    middle(s, 320, 178, &trf!("{} LIBERES, SANS RETOUR POSSIBLE", "{} FREED, CANNOT BE UNDONE", i.note), PALE);
                    middle(s, 320, 200, tr("ENTREE: SUPPRIMER    ECHAP: GARDER", "ENTER: DELETE    ESC: KEEP"), WHITE);
                }
            }
            View::Folder { path, list, at } => {
                let from = folder_top(*at, list.len());
                let lines: Vec<_> = list.iter().skip(from).take(FOLDERS).map(|l| (fitted(l, 45, None), String::new())).collect();
                let title = if path.as_os_str().is_empty() { tr("OU SONT TES JEUX ?", "WHERE ARE YOUR GAMES?").into() } else { path.to_string_lossy() };
                menu(s, &folder_list(list.len()), &title, &lines, at - from, self.tick, tr("VA DANS LE DOSSIER, PUIS CHOISIR CE DOSSIER", "GO TO THE FOLDER, THEN CHOOSE THIS FOLDER"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::Item;
    fn blank() -> Box<Screen> { vec![0; PW * PH].into_boxed_slice().try_into().unwrap() }
    fn press(l: &mut Launcher, f: impl Fn(&mut Input)) -> Order { let mut i = Input::default(); f(&mut i); l.update(&i) }
    fn entry(n: &str, kind: u8) -> Entry { Entry { name: n.into(), kind, place: crate::zip::Place::File(n.into()), patch: None } }
    fn launcher() -> Launcher {
        let g = |n: &str, k: u8| Game { entry: entry(n, k), state: false };
        Launcher::new(Config::default(), vec![g("Kirby", 0), g("Metroid Fusion", 0), g("Metroid II", 0), g("Zelda", 0)])
    }
    fn book() -> Book {
        let t = |n: u32, got| crate::ra::Trophy { id: n, title: format!("Succès {n}"), text: "Une description plutôt longue, qui dépasse la largeur prévue".into(), points: 5, badge: "1".into(), got, trigger: None };
        Book { game: 1, title: "Jeu".into(), icon: "Images/1".into(), list: (0..30).map(|n| t(n, n % 3 == 0)).collect() }
    }

    #[test]
    fn search_then_play() {
        let mut l = launcher();
        press(&mut l, |i| i.text = "oid met".into());
        assert_eq!(l.shown, [1, 2]);
        press(&mut l, |i| i.right = true);
        press(&mut l, |i| i.ok = true);
        assert_eq!(press(&mut l, |i| i.ok = true), Order::Play(entry("Metroid II", 0), false));
        assert_eq!(l.cfg.recents, ["Metroid II.sms"]);
        // A saved state adds a line below.
        l.selected_mut().unwrap().state = true;
        press(&mut l, |i| i.ok = true); press(&mut l, |i| i.down = true);
        assert_eq!(press(&mut l, |i| i.ok = true), Order::Play(entry("Metroid II", 0), true));
        // Escape clears the search before leaving.
        assert_eq!(press(&mut l, |i| i.back = true), Order::Nothing);
        assert_eq!((l.shown.len(), press(&mut l, |i| i.back = true)), (4, Order::Quit));
    }

    #[test]
    fn tabs_and_favorites() {
        let mut l = launcher();
        press(&mut l, |i| i.ok = true); press(&mut l, |i| i.down = true); press(&mut l, |i| i.ok = true);
        assert_eq!(l.cfg.favorites, ["Kirby.sms"]);
        for shown in [&[0][..], &[], &[0, 1, 2, 3]] { press(&mut l, |i| i.page_down = true); assert_eq!(l.shown, shown); }
    }

    #[test]
    fn a_mod_is_found_then_played() {
        let mut l = launcher();
        let open = |l: &mut Launcher| { press(l, |i| i.ok = true); press(l, |i| i.up = true); press(l, |i| i.ok = true); };
        l.mods = "mods".into();
        open(&mut l);
        assert_eq!(press(&mut l, |i| i.ok = true), Order::Ask(entry("Kirby", 0), Ask::Mods));
        // Nothing to choose until the answer comes.
        assert_eq!(press(&mut l, |i| i.ok = true), Order::Nothing);
        let page = || Mods { title: "t".into(), list: ["mods/k/Autre.ips", "Kirby - Bleu.ips"].map(|p| Item { name: p.into(), note: "1 KO".into(), pick: Pick::Play(p.into()), picture: String::new(), about: "Des mots. ".repeat(90) }).into(), ..Mods::default() };
        l.found(Ok(page()));
        // Deleting asks first, and only what is ours.
        press(&mut l, |i| i.erase = true);
        press(&mut l, |i| i.back = true);
        press(&mut l, |i| i.menu = true);
        assert_eq!(press(&mut l, |i| i.ok = true), Order::Ask(entry("Kirby", 0), Ask::Delete("mods/k/Autre.ips".into(), false)));
        l.found(Ok(page()));
        press(&mut l, |i| i.down = true); press(&mut l, |i| i.erase = true);
        assert!(l.status.starts_with("CE MOD EST"));
        press(&mut l, |i| i.down = true);
        press(&mut l, |i| i.down = true);
        let Order::Play(e, false) = press(&mut l, |i| i.ok = true) else { panic!() };
        assert_eq!((e.id().as_str(), &l.cfg.recents[..]), ("Kirby + Kirby - Bleu.sms", &["Kirby.sms".to_string()][..]));
        // An answer that comes too late, then a refusal.
        l.found(Err("tard".into()));
        assert!(l.status.is_empty());
        open(&mut l); press(&mut l, |i| i.ok = true); l.found(Err("non".into()));
        assert_eq!(l.status, "non");
        // Back to the page before, then to the list.
        assert!(matches!(&l.view, View::Mods { page, .. } if page.list.len() == 2));
        press(&mut l, |i| i.back = true);
        assert_eq!(press(&mut l, |i| i.back = true), Order::Quit);
    }

    #[test]
    fn settings_survive_a_restart() {
        let mut c = Config { dir: "C:\\Jeux = SMS".into(), ..Config::default() };
        let mut p = Pause::new(false, Default::default(), 0, vec![]);
        let b = Book::default();
        let mut press = |c: &mut Config, f: fn(&mut Input)| { let mut i = Input::default(); f(&mut i); p.update(&i, c, &b) };
        for _ in 0..3 { press(&mut c, |i| i.up = true); } press(&mut c, |i| i.ok = true); // settings
        press(&mut c, |i| i.ok = true); // in a window
        press(&mut c, |i| i.down = true); press(&mut c, |i| i.left = true); // volume
        for _ in 0..2 { press(&mut c, |i| i.up = true); } press(&mut c, |i| i.ok = true); // the other language
        assert!(c.english && tr("OUI", "YES") == "YES");
        for _ in 0..7 { press(&mut c, |i| i.up = true); } press(&mut c, |i| i.ok = true); // keys
        press(&mut c, |i| i.ok = true); press(&mut c, |i| i.key = Some(0x51)); // up = Q
        press(&mut c, |i| i.back = true);
        assert!(!c.full && c.volume == 9 && c.keys[0] == 0x51 && c.keys[1..] == [0; N - 1]);
        press(&mut c, |i| i.down = true); press(&mut c, |i| i.ok = true); // pads: the first button is the fifth one, X repeats it
        press(&mut c, |i| i.ok = true); press(&mut c, |i| (i.ok, i.pad) = (true, Some(4)));
        for _ in 0..3 { press(&mut c, |i| i.down = true); } press(&mut c, |i| i.ok = true); press(&mut c, |i| i.pad = Some(2));
        press(&mut c, |i| i.back = true);
        assert!(c.pad == [[5, 0, 0, 3, 0], [0; JOBS]] && pad_jobs(&c.pad[0]) == [16, 10, 512, 4, 0] && pad_jobs(&c.pad[1]) == [5, 10, 512, 0, 0]);
        // The left trigger given by the second player still goes back in time for the first.
        let own = [[0; JOBS], [7, 0, 0, 0, 0]];
        assert!(unused(&own, &[64, 0], 6) && !unused(&own, &[0, 64], 6) && unused(&own, &[0, 128], 7) && !unused(&own, &[64, 64], 7));
        // Connecting: the password goes to the server only.
        press(&mut c, |i| i.down = true); press(&mut c, |i| i.down = true); press(&mut c, |i| i.ok = true);
        press(&mut c, |i| i.text = "Moi".into()); press(&mut c, |i| i.ok = true); press(&mut c, |i| i.text = "secret".into()); press(&mut c, |i| i.ok = true); press(&mut c, |i| i.ok = true);
        assert!(c.ask == Some(("Moi".into(), "secret".into())) && !c.write().contains("secret"));
        press(&mut c, |i| i.back = true); press(&mut c, |i| i.back = true);
        assert_eq!(press(&mut c, |i| i.back = true), Choice::Resume);
        (c.ask, c.said) = (None, String::new());
        (c.user, c.token) = ("Moi".into(), "abc".into());
        c.waiting.push(Waiting { user: "Moi".into(), id: 5, hash: "ff".into(), when: 9 });
        assert!(Config::read(&c.write()) == c);
    }

    #[test]
    fn a_game_has_its_own_settings() {
        let mut c = Config { filter: 1, ..Config::default() };
        let first = c.clone();
        c.enter(None);
        assert!(c.own == Some(false));
        c.part();
        (c.filter, c.volume, c.keys[0]) = (2, 5, 0x51);
        // The game keeps its part, all of them the rest.
        let (all, own) = (Config::read(&c.write()), c.game());
        assert!(all.filter == 1 && all.volume == 5 && all.keys[0] == 0);
        c.leave();
        assert!(c == Config { volume: 5, ..first.clone() });
        c.enter(Some(&own));
        assert!(c.filter == 2 && c.keys[0] == 0x51 && c.own == Some(true));
        c.part();
        assert!(c.filter == 1 && c.own == Some(false));
        // Without its own, a change is for all.
        c.filter = 3;
        c.leave();
        assert!(c.filter == 3 && c.own.is_none());
    }

    #[test]
    fn the_menu_key_and_the_mouse() {
        let (mut c, b) = (Config { own: Some(false), ..Config::default() }, Book::default());
        let mut p = Pause::new(true, Default::default(), 0, vec![]);
        let at = |[x, y, ..]: [i32; 4], click| Input { mouse: Some([x + 9, y + 9]), click, ..Default::default() };
        // The mouse chooses, a click opens, the right button goes back.
        assert_eq!(p.update(&at(Pause::line(5), false), &mut c, &b), Choice::Stay);
        assert!(p.at == 5 && p.settings.is_none());
        p.update(&at(Pause::line(5), true), &mut c, &b);
        let l = p.settings.as_ref().unwrap().list(&c);
        p.update(&at([l.x, l.line(0), 0, 0], true), &mut c, &b);
        assert!(!c.full);
        p.update(&at([l.x, l.line(4), 0, 0], true), &mut c, &b);
        p.update(&Input { ok: true, ..Default::default() }, &mut c, &b);
        assert!(p.settings.as_ref().is_some_and(|s| s.page == Page::Keys && s.waiting));
        // F1 leaves from anywhere, and is no key for a game.
        assert_eq!(p.update(&Input { toggle: true, key: Some(0x70), ..Default::default() }, &mut c, &b), Choice::Resume);
        assert_eq!(c.keys, [0; N]);
        p.settings = None;
        // Starting again is asked twice; moving forgets it. A click beside the menu does nothing.
        p.at = 6;
        let ok = Input { ok: true, ..Default::default() };
        assert_eq!(p.update(&ok, &mut c, &b), Choice::Stay);
        p.update(&Input { up: true, ..Default::default() }, &mut c, &b); p.update(&Input { down: true, ..Default::default() }, &mut c, &b);
        // Even when the same click goes elsewhere.
        p.update(&ok, &mut c, &b); p.update(&at(Pause::line(4), true), &mut c, &b); p.codes = None;
        assert_eq!(p.update(&at(Pause::line(6), true), &mut c, &b), Choice::Stay);
        p.sure = false;
        assert_eq!([0; 2].map(|_| p.update(&ok, &mut c, &b)), [Choice::Stay, Choice::Reset]);
        assert_eq!(p.update(&Input { mouse: Some([500, 200]), click: true, ..Default::default() }, &mut c, &b), Choice::Stay);
        // A click on a field of the account only goes there.
        let mut p = Settings { page: Page::Account, ..Settings::new(true) };
        let l = p.list(&c);
        for k in [1, 0] { p.update(&at([l.x, l.line(k), 0, 0], true), &mut c); }
        p.update(&Input { text: "Moi".into(), ..Default::default() }, &mut c);
        assert!(p.user == "Moi" && p.at == 0);
        p.update(&at([l.x, l.line(2), 0, 0], true), &mut c);
        assert!(!c.said.is_empty());
        // The launcher: a game, once to choose it, twice to open it; F1 opens and closes the settings, where the folder is.
        let mut l = launcher();
        for _ in 0..2 { l.update(&at([107, 60, 0, 0], true)); }
        assert!(l.at == 1 && matches!(l.view, View::Actions(0)));
        assert_eq!(l.update(&at(action(0), true)), Order::Play(entry("Metroid Fusion", 0), false));
        press(&mut l, |i| i.away = true);
        press(&mut l, |i| i.toggle = true);
        assert!(matches!(l.view, View::Settings(_)));
        press(&mut l, |i| i.toggle = true);
        assert!(matches!(l.view, View::List));
        press(&mut l, |i| i.menu = true);
        for _ in 0..6 { press(&mut l, |i| i.down = true); }
        press(&mut l, |i| i.ok = true);
        assert!(matches!(l.view, View::Folder { .. }));
    }

    #[test]
    fn a_state_goes_to_its_place() {
        let slot = || Some(Slot { shot: vec![0x123456; 160 * 144], wide: 160, age: 90 });
        let mut c = Config::default();
        let mut p = Pause::new(false, [slot(), None, slot(), None, None, None], 0, vec![]);
        let mut s = blank();
        let b = book();
        let mut press = |f: fn(&mut Input)| { let mut i = Input::default(); f(&mut i); let r = p.update(&i, &mut c, &b); p.draw(&mut s, &c, "JEU", (160, 144), (&b, &Pictures::new()), 0, None); r };
        press(|i| i.down = true); press(|i| i.down = true); press(|i| i.ok = true);
        for _ in 0..40 { press(|_| {}); }
        // Nothing to load in the second place.
        press(|i| i.right = true);
        assert_eq!(press(|i| i.ok = true), Choice::Stay);
        press(|i| i.right = true);
        assert_eq!(press(|i| i.ok = true), Choice::Load(2));
        for _ in 0..40 { press(|_| {}); }
        press(|i| i.back = true); press(|i| i.up = true); press(|i| i.ok = true);
        press(|i| i.right = true);
        assert_eq!(press(|i| i.ok = true), Choice::Save(1));
        press(|i| i.back = true); press(|i| i.down = true); press(|i| i.down = true); press(|i| i.ok = true);
        for _ in 0..40 { press(|i| i.down = true); }
        // From the last line: its badges and those of the two lines above, after the picture of the game.
        assert_eq!(p.wanted(&b).len(), 1 + 30 - 2 * 7);
        assert!(s.contains(&GOLD));
    }

    #[test]
    fn a_cheat_code_is_typed_then_deleted() {
        let mut c = Config::default();
        let mut p = Pause::new(false, Default::default(), 0, cheats::read("0100:07 Un nom vraiment trop long pour tenir sur la ligne\n- BONJOUR"));
        let (mut s, b) = (blank(), Book::default());
        let mut press = |f: fn(&mut Input)| { let mut i = Input::default(); f(&mut i); p.update(&i, &mut c, &b); p.draw(&mut s, &c, "JEU", (160, 144), (&b, &Pictures::new()), 0, None); cheats::write(&p.cheats) };
        for _ in 0..4 { press(|i| i.down = true); } press(|i| i.ok = true);
        assert!(press(|i| i.ok = true).starts_with("- 0100:07 Un"));
        press(|i| i.up = true); press(|i| i.ok = true);
        // A wrong one is not added.
        press(|i| i.text = "c0a1:0".into()); press(|i| i.up = true);
        assert_eq!(press(|i| i.ok = true).lines().count(), 2);
        press(|i| i.text = " 3".into()); press(|i| i.ok = true); press(|i| i.text = "Vies infinies".into()); press(|i| i.ok = true);
        assert!(press(|i| i.ok = true).ends_with("- BONJOUR\nC0A1:03 Vies infinies\n"));
        press(|i| i.up = true); press(|i| i.key = Some(0x2E)); press(|i| i.up = true);
        assert_eq!(press(|i| i.erase = true), "C0A1:03 Vies infinies\n");
        press(|i| i.back = true);
        for _ in 0..30 { p.cheats.push(p.cheats[0].clone()); }
        for k in 0..31 { Codes { at: k, new: None, wrong: false }.draw(&mut s, &p.cheats, 0); }
    }

    #[test]
    fn effects_end_on_the_game() {
        // Small, usual and large windows, then one resized in the middle.
        for (w, h) in [(1, 1), (160, 144), (1080, 720), (2160, 1440)] {
            let (old, new) = (vec![0x202020; w * h], (0..(w * h) as u32).collect::<Vec<_>>());
            let mut e = Effect::loaded(1, (old.clone(), w), (new.clone(), w));
            let mut last = vec![];
            while e.holds() { last = old.clone(); assert!(e.draw(&mut last, w)); }
            // Nearly full when the game goes on, and no trace once it is over.
            assert!(last.iter().zip(&new).filter(|(a, b)| a == b).count() * 10 >= w * h * 8 || w < 200, "{w}");
            let mut n = 0;
            while e.draw(&mut vec![0; 64 * 48], 64) { n += 1; assert!(n < 200); }
            let mut e = Effect::saved(0, (new, w));
            assert!(!e.holds());
            while e.draw(&mut last, w) {}
            let mut t = Toast::new("Bravo".into(), "Un succès".into(), String::new());
            let mut n = 0;
            while t.draw(&mut old.clone(), w, &Pictures::new()) { n += 1; assert!(n < 400); }
        }
        let c = chime(true, 48000);
        assert!(c.len() == 9600 && c.iter().any(|s| s[0] > 2000) && c[9599][0].abs() < 700);
    }

    #[test]
    fn every_screen_can_be_drawn() { for english in [false, true] { lang::set(english); draw_all(); } }
    fn draw_all() {
        let mut s = blank();
        let mut l = launcher();
        // Very narrow and very flat ones too.
        let art: Pictures = [("/a", 1), ("0/Metroid II", 300), ("0/Zelda", 20)].into_iter().map(|(n, w)| (n.to_string(), Some((w, vec![0xABCDEF; 300])))).collect();
        assert_eq!([0, 4, 6, 8, 299].map(|at| first(at, 300, 3)), [0, 0, 1, 1, 97]);
        l.games[0].entry.name = "Une très longue ligne ~ qui dépasse largement la place prévue [!] 日本".into();
        assert_eq!([(0, 0), (6, 3), (99, 0)].map(|(o, k)| (pop(o, k) * 100.0).round()), [0.0, 0.0, 100.0]);
        assert!((0..60).any(|o| pop(o, 0) > 1.05));
        let mut windows = 0;
        for k in 0..600 {
            let i = Input { ok: k % 7 == 0, down: k % 3 == 0, menu: k % 41 == 0, back: k % 23 == 0, right: k % 11 == 0, ..Default::default() };
            l.update(&i);
            if k == 300 || k == 400 { l.view = waiting(Mods { title: "t".into(), list: (0..40).map(|_| Item { name: "Mod".into(), note: "1 KO".into(), pick: Pick::Delete("m".into()), picture: "/a".into(), about: "Un mot ".repeat(200) }).collect(), gallery: k == 300, ..Mods::default() }, vec![]); }
            l.draw(&mut s, Err("PAS\nD'APERCU"), &art);
            windows += (s.contains(&WHITE) && s.contains(&PANEL)) as u32;
        }
        assert!(windows > 50, "{windows}");
    }
}
