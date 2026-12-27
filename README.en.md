# segamark3native

[Français](README.md) · **English**

Your Master System and Mark III games recompiled to native x86-64 code for Windows PCs, in a single launcher. Written in Rust, with no dependency.

**No game is included**, nor any code by Sega: you need your own copies.

## Getting started

Download `segamark3native-0.5.0-windows-x64.zip` from the [Releases](https://github.com/zeranemesis/segamark3native/releases), unzip it and run `segamark3native.exe`.
64-bit Windows is required. The program is not signed: Windows or an antivirus may ask for confirmation, or block it.

- Double-click: the launcher. Choose the folder of your games (`.sms`, `.zip`, and zip inside a zip): nothing is extracted.
- Or drop a game, a zip or a folder on the program.
- Player 1: arrows, W and X, Enter for PAUSE. Player 2: I J K L, G and H. Everything can be changed in the menu, Controls page.
- Light gun, paddle and trackball: the mouse, in the games that use them.
- F1 in a game: the menu, the same as in the other launchers: Saved states, Display, Smoothness, Sound, Controls, Cheat codes, Achievements, Restart, Quit the game. F1 again: back to the game, from anywhere in the menu. Esc opens it too.
  In the launcher, F1 opens the settings, folder of the games included, and Esc quits.
- Menus work with the keyboard, a pad or the mouse: click to choose, right click to go back, wheel to scroll.
- F5 / F7: save / load a state (6 slots with their picture, chosen in the menu).
  F6: next slot. F8: slow motion. F9: frame by frame. F12: screenshot (`%APPDATA%\segamark3native\captures`).
  Tab: fast forward. Backspace: rewind.
- Display: "Smoothing strength" (Light, Medium, Strong) for the smooth filter; "Equal pixels" (whole-number scaling, off by default).
  Smoothness: "Pause in background" (on by default) and "Resume where I left".
- Everything opens in full screen. F11, Alt+Enter or the "Full screen" setting switch to a window; a game always starts in full screen.
- Xbox and other gamepads: triggers to fast forward and rewind, Select + Start for the menu.
  The buttons of each player, automatic fire and the stick dead zone are chosen on the Controls page.
- A game played for more than ten seconds is kept when you leave it: in the launcher, RESUME THE GAME goes back to it.
- A `.sav` or `.srm` save next to the game is picked up the first time; it is never modified.

## Mods

In the launcher, choose a game, then MODS. A mod can come:

- from GameBanana: the launcher looks for the game and shows its mods as pictures. Enter opens the page of the mod: picture, author, description,
  and the size of each file before installing it. Only files that the site's antivirus reported clean are offered;
- from elsewhere: put `Game.ips` or `Game - Name.bps` next to the game, or any name in `%APPDATA%\segamark3native\mods\Game.sms`.

IPS, BPS, UPS and xdelta patches, or a whole `.sms` game, alone or in a zip, 7z or rar archive. Everything is applied in memory:
the original game is never modified, and each mod has its own saves and states.
A BPS, a UPS or an xdelta refuses a different version of the game; an IPS cannot tell. Not supported: xdelta packed with DJW or FGK, two rare options.

### Disk space

MODS then DISK SPACE: the room taken by mods, pictures and saved games, and the free space of the disk.
The mods of all games are listed there from largest to smallest, with their picture and description.

- Enter, or Del in the list of a game: delete a mod, after a question. This is permanent.
- CLEAR STORED PICTURES: covers and badges come back from the internet when they are shown.
- A mod placed next to the game is never deleted by the program.

Only folder written to: `%APPDATA%\segamark3native` (settings, saves, states, cheat codes, mods, pictures).

## Cheat codes

In a game: F1, then Cheat codes. Enter turns a code on or off, Del deletes it; under "New code", type the code and its name, then "Add this code".

- Game Genie: `123-456` or `123-456-789`. It changes the program of the game, without touching the file.
- Action Replay: `00C0-A103`. It holds a value in memory, written again on every frame.
- Address and value: `C0A1:03`, or `4123?3E:00` to change only the value `3E`.
- Several codes for one cheat: `00C-5DE-5D4+03C-59E-91A`.

No code is included. Those of each game, and of each mod, are in `%APPDATA%\segamark3native\triches\Game.sms.txt`, one per line with its name; `- ` before a code turns it off.
Some codes only act at the start of a game: "Restart" takes them into account. A bad code can freeze the game: turn it off and restart.
A code found for the Game Gear, or for another version of the game, usually does nothing.

## Settings

In French or English: the language of Windows decides on the first run, then the "Langue / Language" line.
By default, no more flickering sprites, and the FM sound of the Japanese consoles in the games that have one.
Optional: filters (xBR, flat or curved TV, LCD screen), dithering melted into real transparency, hidden left border, processor +50 % or ×2 against slowdowns, 50 or 60 frames per second,
frames run ahead to reduce input lag, 3-D games without glasses or in red and cyan.
"Sync to the screen" follows the rate of the screen, for even scrolling: 60, 120, 180 or 240 Hz screens,
and 50, 100 or 200 Hz for European games. On others, and without Direct3D 11, a timer sets the pace. When the screen does, the buttons are read at the last moment before each picture.
With a graphics card, the card computes the filters, and the TV gains a glow and a mask; without one, the TV stays flat and simpler.
"Own settings for this game", on the Display page, keeps picture, console, keys and gamepad for that game alone.
FM sound, frame rate and console change the next time the game starts.

## Covers

Those of the libretro project, on GitHub: for each game shown, the launcher asks for the picture with its name, then keeps a small copy
(about 100 KB). Without a picture, it draws the cartridge. The "Covers (Internet)" setting stops these requests.

## RetroAchievements

Achievements page of the menu: name and password of the account. The password is sent once to the site, never written;
the token received is kept as plain text in the settings, and "Log out" erases it. Without an account, nothing is sent to RetroAchievements.
"Softcore" mode only. An achievement earned offline is kept and sent later.
The site does not know this program: it may refuse achievements until it has accepted it.

## If the program crashes

It writes `%APPDATA%\segamark3native\plantage.txt`: version, name of the game and place of the error. The launcher says so on the next start.
This file is sent to nobody; you can attach it to an [issue on GitHub](https://github.com/zeranemesis/segamark3native/issues).

## Status

Young version: every game has been started, none has been played to the end.

- A few test programs and demos stay frozen or empty.
- Some games made no sound when starting, and we have not checked one by one whether that is normal.
- Gamepads, aiming with the mouse and signing in to RetroAchievements have been tried little so far.

Not supported: Game Gear and SG-1000 games, Graphic Board, online play, RetroAchievements leaderboards and "hardcore" mode.

## Building and checking

    cargo build --release
    cargo test --release
    target\release\segamark3native.exe --bench game.sms 600 picture.bmp
    target\release\segamark3native.exe --window game.sms 900
    python tests/collection.py "../Master System" output

`--window` plays the game on the screen and measures how regular the frames are. Without a game at hand, `python tests/demo.py demo.sms` makes a small test program.
The last command plays every game of a folder and writes `output/report.txt`. No instruction of a game is interpreted: its blocks are looked for and translated when it loads,
and those that could not be found are translated the first time they run. The role of each source file is listed in the [French README](README.md#comment).

## Licences

Free software, under the GPL-3.0 licence or later: see [LICENSE](LICENSE). You may use, change and share it, provided that you also give the source code under the same licence.

The FM sound follows emu2413, the achievement rules follow rcheevos and the smooth filter follows xBR, by Hyllian; the letters of the menu are Rounded M+: their licences are in [LICENCES.txt](LICENCES.txt).

Sega, Master System and Mark III are trademarks of Sega. segamark3native is neither affiliated with nor endorsed by Sega.
