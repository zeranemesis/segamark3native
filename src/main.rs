//! segamark3native: Master System games turned into native code in memory, then run. No emulated processor, nothing of a game on the disk.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(function_casts_as_integer)]
mod art; mod asm; mod bench; mod carts; mod cheats; mod console; mod crash; mod filter; mod fm; mod font; mod jit; mod lang; mod late; mod menu; mod mods; mod net; mod pause; mod png; mod psg; mod ra; mod sms; mod ui; mod vdp; mod win; mod xdelta; mod z80; mod zip;
#[cfg(windows)] mod audio;
#[cfg(not(windows))] use linux::short as audio;
#[cfg(windows)] mod image;
#[cfg(not(windows))] use linux::image;
#[cfg(not(windows))] #[allow(dead_code)] mod linux;
#[cfg_attr(not(windows), path = "screen_linux.rs")] mod screen;
#[cfg(test)] mod check;

/// Windows would run a program it finds unimportant on its slowest cores, or stretch its waits.
fn full_speed() {
    #[cfg_attr(windows, link(name = "kernel32"))]
    extern "system" { fn GetCurrentProcess() -> isize; fn SetProcessInformation(p: isize, what: i32, d: *const [u32; 3], size: u32) -> i32; }
    // Power throttling: version 1, speed and timers under control, both off.
    unsafe { SetProcessInformation(GetCurrentProcess(), 4, &[1, 5, 0], 12); }
}

fn main() {
    #[cfg(not(windows))]
    linux::start();
    full_speed();
    crash::watch();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--bench", rom, n] => bench::run(rom, n.parse().unwrap_or(3600), None),
        ["--bench", rom, n, out] => bench::run(rom, n.parse().unwrap_or(3600), Some(out)),
        ["--many"] => bench::many(),
        ["--list", dir] => bench::list(dir),
        ["--window", rom, n, ref more @ ..] => win::measure(std::path::Path::new(rom), n.parse().unwrap_or(600), more.first().and_then(|f| f.parse().ok()).unwrap_or(0), more.contains(&"sync"), more.contains(&"card"), more.contains(&"tot")),
        ["--check"] => bench::check(),
        [path, ..] => win::direct(std::path::Path::new(path)),
        [] => win::launcher(None),
    }
}
