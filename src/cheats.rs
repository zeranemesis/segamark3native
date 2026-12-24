//! Cheat codes: Game Genie (`001-23B-1C2`, or its first six digits), Action Replay (`00C0-A103`), or an address and a value, `C0A1:03`, with an optional comparison, `4123?3E:00`; several joined by `+` make one cheat.

/// One line of the file of a game, as it was written: codes that make no sense are kept.
#[derive(Clone, PartialEq, Debug)]
pub struct Cheat { pub code: String, pub name: String, pub on: bool }
/// `to` is seen at `at`; only over `was`, if given.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Poke { pub at: u16, pub was: Option<u8>, pub to: u8 }
impl Poke { pub fn over(&self, v: u8) -> u8 { if self.was.is_none_or(|w| w == v) { self.to } else { v } } }

pub fn decode(code: &str) -> Option<Vec<Poke>> { code.split(['+', ',']).map(one).collect() }
fn one(code: &str) -> Option<Poke> {
    let digits = |t: &str| t.chars().map(|c| c.to_digit(16)).collect::<Option<Vec<_>>>();
    let all = |d: &[u32]| d.iter().fold(0, |n, d| n << 4 | d);
    if let Some((at, to)) = code.split_once(':') {
        let (at, was) = at.split_once('?').map_or((at, None), |(at, was)| (at, Some(was)));
        let byte = |t: &str| digits(t).filter(|d| d.len() == 2).map(|d| all(&d) as u8);
        let at = match digits(at)?[..] { [0, 0, ref d @ ..] | ref d if d.len() == 4 => all(d) as u16, _ => return None };
        return Some(Poke { at, was: match was { Some(w) => Some(byte(w)?), None => None }, to: byte(to)? });
    }
    let d = digits(&code.replace('-', ""))?;
    match d.len() {
        8 if d[..2] == [0, 0] => Some(Poke { at: all(&d[2..6]) as u16, was: None, to: all(&d[6..]) as u8 }),
        // The digit between the last two only guards against typing errors.
        6 | 9 => Some(Poke { at: (all(&d[2..5]) | (d[5] ^ 15) << 12) as u16, was: d.get(6).map(|h| ((h << 4 | d[8]) as u8).rotate_right(2) ^ 0xBA), to: all(&d[..2]) as u8 }),
        _ => None,
    }
}
/// Those turned on.
pub fn pokes(l: &[Cheat]) -> Vec<Poke> { l.iter().filter(|c| c.on).filter_map(|c| decode(&c.code)).flatten().collect() }

/// A code and its name on each line; `- ` before those turned off.
pub fn read(t: &str) -> Vec<Cheat> {
    t.trim_start_matches('\u{FEFF}').lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| {
        let (on, l) = l.strip_prefix("- ").map_or((true, l), |l| (false, l.trim_start()));
        let (code, name) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
        Cheat { code: code.into(), name: name.trim_start().into(), on }
    }).collect()
}
pub fn write(l: &[Cheat]) -> String { l.iter().map(|c| format!("{}{}\n", if c.on { "" } else { "- " }, format!("{} {}", c.code, c.name).trim_end())).collect() }

#[test]
fn codes_are_understood() {
    let poke = |at, was, to| Some(Poke { at, was, to });
    for (code, is) in [("00C0-A103", poke(0xC0A1, None, 3)), ("00c0a103", poke(0xC0A1, None, 3)), ("C0A1:03", poke(0xC0A1, None, 3)), ("00C0A1:03", poke(0xC0A1, None, 3)),
        ("4123?3E:00", poke(0x4123, Some(0x3E), 0)), ("001-23B", poke(0x4123, None, 0)), ("001-23B-1C2", poke(0x4123, Some(0x3E), 0)),
        ("", None), ("BONJOUR", None), ("12C0-A103", None), ("C0A1:3", None), ("C0A1?:03", None), ("0C0A1:03", None), ("é01-23B", None)] { assert_eq!(decode(code), is.map(|p| vec![p]), "{code}"); }
    // Published for Alex Kidd in Miracle World and for Sonic The Hedgehog.
    assert_eq!(decode("998-2AF-E66"), Some(vec![Poke { at: 0x082A, was: Some(3), to: 0x99 }]));
    assert_eq!(decode("00C-5DE-5D4+03C-59E-91A"), Some(vec![Poke { at: 0x1C5D, was: Some(0xAF), to: 0 }, Poke { at: 0x1C59, was: Some(0x1C), to: 0x03 }]));
    for code in ["001-23B+", "+", "001-23B+BONJOUR"] { assert_eq!(decode(code), None, "{code}"); }
    let t = "C0A1:03 Vies infinies\n- 001-23B-1C2\n# une note\n";
    let l = read(&format!("\u{FEFF}{}", t.replace('\n', "\r\n\r\n")));
    assert_eq!((write(&l).as_str(), pokes(&l)), (t, vec![Poke { at: 0xC0A1, was: None, to: 3 }]));
}

#[test]
fn codes_change_the_game() {
    // LD A,(0100); LD (C010),A; LD A,5; LD (C011),A; LD A,(C012); LD (C013),A; JR back.
    let mut rom = vec![0; 0x4000];
    rom[..19].copy_from_slice(&[0x3A, 0x00, 0x01, 0x32, 0x10, 0xC0, 0x3E, 5, 0x32, 0x11, 0xC0, 0x3A, 0x12, 0xC0, 0x32, 0x13, 0xC0, 0x18, 0xED]);
    rom[0x100] = 7;
    let mut c = crate::sms::Console::new(rom, crate::carts::kind(&[], "Jeu")).unwrap();
    let mut seen = |t: &str| { c.cheat(pokes(&read(t))); c.play(0, false); c.play(0, false); [0x10, 0x11, 0x13].map(|k| c.seen(k)) };
    assert_eq!(seen(""), [7, 5, 0]);
    // Data, a number inside an instruction, memory; then only what is expected there; then everything comes back.
    assert_eq!(seen("0100:09\n0007:63\nC012:21"), [9, 0x63, 0x21]);
    assert_eq!(seen("0100?07:0A\n0007?06:63\n- C012:22"), [10, 5, 0x21]);
    assert_eq!(seen(""), [7, 5, 0x21]);
}
