//! segamark3native: Master System games turned into native code in memory, then run. No emulated processor, nothing of a game on the disk.
#![windows_subsystem = "windows"]
#![allow(function_casts_as_integer)]
mod art; mod asm; mod bench; mod carts; mod cheats; mod console; mod filter; mod fm; mod image; mod jit; mod lang; mod mods; mod net; mod psg; mod ra; mod sms; mod ui; mod vdp; mod win; mod z80; mod zip;
#[cfg(test)] mod check;

/// Windows would run a program it finds unimportant on its slowest cores, or stretch its waits.
fn full_speed() {
    #[link(name = "kernel32")]
    extern "system" { fn GetCurrentProcess() -> isize; fn SetProcessInformation(p: isize, what: i32, d: *const [u32; 3], size: u32) -> i32; }
    // Power throttling: version 1, speed and timers under control, both off.
    unsafe { SetProcessInformation(GetCurrentProcess(), 4, &[1, 5, 0], 12); }
}

fn main() {
    full_speed();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--bench", rom, n] => bench::run(rom, n.parse().unwrap_or(3600), None),
        ["--bench", rom, n, out] => bench::run(rom, n.parse().unwrap_or(3600), Some(out)),
        ["--many"] => bench::many(),
        ["--list", dir] => bench::list(dir),
        ["--check"] => bench::check(),
        [path, ..] => win::direct(std::path::Path::new(path)),
        [] => win::launcher(None),
    }
}
