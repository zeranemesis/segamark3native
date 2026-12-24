//! What cannot be read in a game: the chip that changes its banks, what it wants in the sockets, and the television it was made for.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Chip {
    None, Sega, Codemasters,
    /// Korean: one bank of 16K at A000; two at 4000 and 8000; four of 8K; those of the MSX, and with the start of Nemesis.
    Korea16, Korea16b, Janggun, Msx, Nemesis,
    /// Several games in one cartridge.
    Multi8, Multi4x8, Multi16, Multi2x16, Multi2x16b, Multi32, Multi32x16, Mega, MegaB, Hicom, Zemina, Zemina4x8, Hwasung,
}
/// What is plugged besides pads. `Gun` keeps the pads.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Plug { Pads, Gun, Paddle, Ball }

/// By sum (CRC-32) of the whole file. The list follows the compatibility notes of Genesis Plus GX and SMS Power.
const CHIPS: &[(Chip, &[u32])] = &[
    // Data Storm: 32 KB, and yet it reads its drawings through a page.
    (Chip::Sega, &[0xFF67359B]),
    (Chip::Codemasters, &[0x29822980, 0x8813514B, 0xB9664AE1, 0xA577CE46, 0xEA5C3A6F]),
    (Chip::Korea16, &[0x89B79E77, 0x929222C4, 0x18FB98A3, 0x97D03541]),
    (Chip::Korea16b, &[0x76C5BDFB, 0x01A2D595, 0x9FA727A0, 0xFB481971]),
    (Chip::Janggun, &[0x192949D5]),
    (Chip::Msx, &[0x445525E2, 0x83F0EEDE, 0xA05258F5, 0x06965ED9, 0x77EFE84A, 0xF89AF3CC, 0x9195C34C, 0x0A77FA5E]),
    (Chip::Nemesis, &[0xE316C06D]),
    (Chip::Multi8, &[0x38B3A72F, 0xD3056492, 0xAB07ECD4, 0x0CDE0938, 0xE6AD4D4B, 0xC29BB8CD, 0x660BF6EC, 0xEB7790DE]),
    (Chip::Multi4x8, &[0xBA5EC0E3, 0x380D7400, 0xC76601E0]),
    (Chip::Multi16, &[0xA67F2A5C]),
    (Chip::Multi2x16, &[0xEDB13847]),
    (Chip::Multi2x16b, &[0xA841C0B7, 0x4E202AA2, 0xBA5D2776]),
    (Chip::Multi32, &[0x4342DB9D]),
    (Chip::Multi32x16, &[0x1B8956D1, 0xD9EF7D69]),
    (Chip::Mega, &[0xF60E71EC, 0x53904167, 0x7F667485, 0xC0AC6956]),
    (Chip::MegaB, &[0x919B4B6E]),
    (Chip::Hicom, &[0x98AF0236, 0x6EBFE1C3, 0x81A36A4F, 0x8D2D695D, 0x82C09B57, 0x4088EEB4, 0xFBA94148, 0x8333C86E, 0x00E9809F]),
    (Chip::Zemina, &[0x7CD51467]),
    (Chip::Zemina4x8, &[0xE6C9C046, 0xD8169FE2, 0x3C339D9E]),
    (Chip::Hwasung, &[0x1B3E032E]),
];
const PLUGS: &[(Plug, &[u32])] = &[
    (Plug::Gun, &[0xFBE5CFBB, 0xE79BB689, 0x43DEF05D, 0x56DCB2D4, 0x861B6E79, 0x5FC74D2A, 0xE167A561, 0x91E93385, 0xE8EA842C, 0xE8215C2E, 0x205CAAE8, 0x23283F37, 0xDA5A7013, 0x79AC8E7F, 0x4B051022, 0xA908CFF5, 0x5359762D, 0x0CA95637]),
    (Plug::Paddle, &[0xF9DBB533, 0xA6FA42D0, 0x29BC7FAD, 0x315917D4]),
    (Plug::Ball, &[0x41C948BF, 0x0CB7E21F, 0xE42E4998]),
];
/// Games with glasses.
const GLASSES: &[u32] = &[0x6BD5C2BF, 0x8ECD201C, 0xFBF96C81, 0x58D5FC48, 0x31B8040B, 0xABD48AD2, 0xA3EF13CB, 0xBBA74147, 0xD6F43DDA, 0x4E684EC0, 0x871562B0, 0x156948F9, 0xFBE5CFBB, 0xE79BB689, 0x43DEF05D, 0x56DCB2D4];
/// Gangster Town and Space Gun: they place a shot 12 dots further right than the other games do. Measured on the marks of the shots.
const FAR: &[u32] = &[0x5FC74D2A, 0xA908CFF5];
/// Games that fail or run wrong at 60 pictures a second.
const EUROPE: &[u32] = &[0x29822980, 0x8813514B, 0xB9664AE1, 0xA577CE46, 0x72420F38, 0x2D48C1D3, 0x1CBB7BF1, 0x1B10A951, 0xC0E25D62, 0x45C50294, 0xC9DBF936, 0xA109A6FE, 0x0047B615, 0xF42E145C, 0x9F951756, 0xF8176918, 0x1575581D, 0x96B3F29E, 0x5B3B922C, 0xD6F2BFCA, 0xCA1D3752, 0x85CFC9C9, 0x332A847D, 0x53A5A999, 0xEE701BE6, 0x38434560];

/// Games that find the FM chip and then crash or stay silent, their code for it being unfinished or damaged: found by playing all of them.
const NO_FM: &[u32] = &[0x3727D8B2, 0x4E3EBB55, 0xD260006A, 0x32F4B791, 0xD40D03C7, 0xA471F450, 0xFBB0A92A, 0x4F530CB2, 0x80EB1FFF, 0xA1D6D963, 0x3D55759B, 0x5359762D, 0xA0CF8B15, 0xBBA74147];

/// Gekioko PunPun Maru v1.0: only starts where no program of the console ran before, whatever its name says. After one, the interrupt already on never lets it go on.
const BARE: &[u32] = &[0x78BBB2EC];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Kind { pub chip: Chip, pub plug: Plug, pub fm: bool, pub glasses: bool, pub pal: bool, pub japan: bool, pub bios: bool, pub gun: i32 }

pub fn crc(d: &[u8]) -> u32 {
    const TABLE: [u32; 256] = { let mut t = [0; 256]; let mut i = 0; while i < 256 { let (mut v, mut k) = (i as u32, 0); while k < 8 { v = v >> 1 ^ if v & 1 != 0 { 0xEDB8_8320 } else { 0 }; k += 1; } t[i] = v; i += 1; } t };
    !d.iter().fold(!0, |c, &b| c >> 8 ^ TABLE[(c as u8 ^ b) as usize])
}

/// `rom`: the game as it was sold, before any patch. `name`: of its file, which often tells where it was sold.
pub fn kind(rom: &[u8], name: &str) -> Kind {
    let sum = crc(rom);
    let find = |l: &[u32]| l.contains(&sum);
    let word = |at: usize| rom.get(at..at + 2).map_or(0, |b| b[0] as u32 | (b[1] as u32) << 8);
    // LD (nnnn),A
    let stores = |to: u16| rom.windows(3).filter(|w| w[0] == 0x32 && w[1] == to as u8 && w[2] == (to >> 8) as u8).count();
    let chip = CHIPS.iter().find(|c| find(c.1)).map(|c| c.0).unwrap_or_else(|| {
        if rom.len() <= 0xC000 { Chip::None }
        else if word(0x7FE6) != 0 && word(0x7FE6) + word(0x7FE8) == 0x10000 { Chip::Codemasters }
        else if stores(0xA000) > 1 && stores(0xFFFF) == 0 { Chip::Korea16 }
        else if stores(0xFFFF) == 0 && stores(0) > 1 && stores(1) > 1 && stores(3) > 1 { Chip::Msx }
        else { Chip::Sega }
    });
    let header = [0x7FF0, 0x3FF0, 0x1FF0].iter().find(|&&a| rom.get(a..a + 8) == Some(b"TMR SEGA")).map(|a| rom[a + 15] >> 4);
    let place = |p: &str| name.contains(&format!("({p}")) || name.contains(&format!(", {p}"));
    let known = ["Japan", "Korea", "Taiwan", "USA", "Europe", "World", "Brazil", "Australia"].iter().any(|p| place(p));
    let japan = if known { (place("Japan") || place("Korea") || place("Taiwan")) && !["USA", "Europe", "World"].iter().any(|p| place(p)) } else { header == Some(3) } || find(BARE);
    Kind {
        chip, japan, fm: !find(NO_FM),
        plug: PLUGS.iter().find(|p| find(p.1)).map_or(Plug::Pads, |p| p.0),
        glasses: find(GLASSES) || name.contains("3-D") || name.contains("Sega 3D"),
        pal: find(EUROPE) || name.contains("(PAL)"),
        bios: name.starts_with("[BIOS]"),
        gun: if find(FAR) { 30 } else { 42 },
    }
}

#[test]
fn kinds() {
    assert_eq!(crc(b"123456789"), 0xCBF4_3926);
    let mut rom = vec![0; 0x20000];
    assert_eq!(kind(&rom, "Jeu (USA)").chip, Chip::Sega);
    rom[0x7FE6..0x7FEA].copy_from_slice(&[0x34, 0x12, 0xCC, 0xED]);
    assert_eq!(kind(&rom, "Jeu").chip, Chip::Codemasters);
    assert_eq!(kind(&rom[..0x8000], "Jeu").chip, Chip::None);
    assert!(kind(&rom, "Jeu (Japan) (En)").japan && !kind(&rom, "Jeu (Japan, Europe) (En)").japan && !kind(&rom, "Jeu (World)").japan);
}
