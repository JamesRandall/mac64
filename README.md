# Mac64

A Commodore 64 for your Mac, or for Linux: a native app in Swift for each (SwiftUI and Metal, or GTK 4 and libadwaita), around an emulator in Rust.

![The welcome screen](docs/welcome.jpg)

- **The machine.** The 6510 with its undocumented instructions, a PAL or NTSC VIC-II, both CIAs, and a 6581 or 8580 SID, all timed to the cycle. Plug in a second disc drive, up to 512K of memory expansion, a printer, a mouse or paddles.
- **Discs, tapes and the rest.** D64, D71, D81, G64, TAP, T64, CRT, PRG, P00, BASIC as text or tokens, 6502 source and SID tunes, or a ZIP of one. They start themselves, and load in seconds. Record to new tapes; what's saved to a disc goes into its file, and the disc window copies files in and out.
- **The Game Library.** Your own games, six programs written for Mac64, and a list of 25 classics to look out. No commercial games are included.
- **Rewind**, save states, screenshots and movies.
- **The debugger.** Goes forwards and backwards, through 6502, your source or BASIC. Breakpoints on code, memory, interrupts, crashes, lines of the picture and lines of BASIC, with conditions and log messages; a profiler and a trace; the hardware's insides, with voices you can silence; a graphics finder.
- **BASIC.** Edit the program in the C64 in a window of its own, and watch its variables.
- **Agents and editors.** An MCP server and a debug adapter, for the C64 in the window or a hidden one.

![The included demo, Sunrise](docs/console.jpg)

![The debugger](docs/debugger.png)

## ROMs

Commodore's ROMs aren't free, so they aren't here. Mac64 comes with free ones instead:

- **BASIC** is Microsoft's own 6502 BASIC, which they published in 2025, fitted to the C64. It's the whole of BASIC V2, with the same tokens, variables and page zero.
- **The KERNAL and characters** are from the [MEGA65 Open ROMs](https://github.com/MEGA65/open-roms), with some changes. The documented calls, vectors and variables are where they should be, but the code between them is different, so programs that jump into the middle of Commodore's won't work. The letters are a slightly different shape.

If you have your own C64's ROMs, drop them on *Machine ▸ ROMs*, in files with any names, and Mac64 knows them by what's in them. With a 1541's as well, it emulates the whole drive, for discs with fast loaders of their own.

## Building

It needs macOS 26, Xcode 26 or later and Rust.

```sh
scripts/build-app.sh          # build/Mac64.app
DEV=1 scripts/build-app.sh    # quicker to build, a little slower to run
scripts/build-wasm.sh         # the core for browsers, build/wasm/c64.wasm
```

If the build says `actool isn't working`, run `xcodebuild -runFirstLaunch` once. Until then the app has a plain icon, not a layered one.

### On Linux

Mac64 is a GNOME app on Linux, with the same core, library, debugger and agent tools. Releases have a `.deb` for Ubuntu and Debian (26.04's libraries or later) and a `.tar.xz` with an installer for others, for Intel and Arm. To build it you need Swift 6.2, Rust, GTK 4 and libadwaita:

```sh
scripts/linux-deps.sh           # what it builds against
scripts/install-linux.sh        # builds it, and installs it in ~/.local
```

Shortcuts use Alt where this page has ⌘, as Ctrl is the C64's. [docs/linux.md](docs/linux.md) has the rest.

## Keys

Type as you always do; or, in Settings, have each key where it was on a C64. The Commodore key is Option, RUN/STOP is Escape, and RESTORE is Page Up or F12. ⌘J makes the cursor keys, Space and Option a joystick; game controllers just work. Most games want port 2, and the Joystick menu swaps them. ⌘V types what's on the clipboard, and ⌘C copies the words on the screen.

On Linux, the Commodore key is right Ctrl (and right Alt, where that isn't AltGr), CTRL is Ctrl, and left Alt does what ⌘ does here.

## Agents, and VS Code

```sh
claude mcp add mac64 -- /Applications/Mac64.app/Contents/MacOS/mac64-mcp --attach
```

*MCP ▸ Connect an AI Agent…* has this with the right path. Without `--attach`, the server has a hidden C64 of its own. The VS Code extension is in [Tools/vscode](Tools/vscode).

## What's where

| | |
|---|---|
| `core` | The emulator, debugger, assembler and file formats. No clocks, threads or windows: the same input always gives the same result |
| `ffi`, `Apps/C64Kit` | The core for C, and that for Swift |
| `cli` | `mac64-cli`, for scripts: runs things, takes pictures, lists BASIC, looks in tapes and discs |
| `Apps/Mac64` | The app; its Linux interface is in `Linux/` |
| `Apps/System` | The libraries it uses on Linux |
| `Tools/C64Agent`, `Tools/mac64-mcp` | The MCP server and debug adapter |
| `resources/programs` | The included programs |
| `resources/roms` | The free ROMs, with the source of BASIC and of the KERNAL's changes |

## Testing

```sh
cargo test --release --workspace
swift test
Tests/scripts/agents.py mcp .build/debug/mac64-mcp resources/programs/Sunrise.asm    # and dap
MAC64_SELFTEST=/tmp/test build/Mac64.app/Contents/MacOS/Mac64    # results.txt, and a picture of each window
Tests/scripts/wasm.mjs ../website    # the browser's build, with the website's own loader
```

Four public suites say how well it's doing:

- [SingleStepTests' 6502 tests](https://github.com/SingleStepTests/65x02): all 2,560,000 pass, cycle by cycle. A sample of them is included; `MAC64_SINGLESTEP` says where the rest are.
- [Klaus Dormann's functional test](https://github.com/Klaus2m5/6502_65C02_functional_tests), which is included, passes.
- Wolfgang Lorenz's suite, in VICE's collection: 314 of 314.
- [VICE's test programs](https://svn.code.sf.net/p/vice-emu/code/testprogs), which `MAC64_VICE_TESTS` says where to find: 816 of the 1,246 that can be judged pass (Lorenz's among them). Another 94 draw the right picture but for the shapes of the free ROM's letters, and some of the rest differ only there too. 62 more need hardware Mac64 hasn't got, 51 need the 1541's own ROM, and 137 need a person to look or press something.

## What it doesn't do yet

- **With the free ROMs**, there are no REL files, no RS-232, the screen can't be read as a file, and tapes can't be VERIFYed or hold data files.
- **Without a 1541's ROM**, Mac64 answers for the drive itself. Loading, saving, commands and reading blocks work, but not programs that send the drive code of their own, as many games' fast loaders do.
- **Drives** are 1541s to a program: D71 and D81 discs work only when Mac64's answering for the drive.
- **Cartridges** are plain ones and Action Replay, Final Cartridge III, Ocean, Fun Play, Super Games, Epyx FastLoad, Game System, Dinamic, Zaxxon, Magic Desk, COMAL-80, EasyFlash and GMod2. Others are turned down.
- **The CIAs' serial ports and the memory expansion** differ from the real ones in some of the finest points of timing, as VICE's tests show. Nothing on the Mac stands in for a light pen.
- States can't be swapped with other emulators.

## Licensing

This project is publicly distributed under the GNU General Public License, version 3 or later.

James Randall, as copyright holder, retains the right to distribute and license his original code under alternative terms, including incorporation into proprietary commercial products published under the Playable Things brand.

Third-party components remain subject to their respective licences. This statement does not alter the rights granted to recipients under the GNU General Public License.

GPL 3. BASIC is © Microsoft, under the MIT licence, and the KERNAL and characters are the Open ROMs project's, under the LGPL 3: see [Licences](Licences).
