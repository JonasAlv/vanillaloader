# vanillaloader

Minimal, zero-dependency 32-bit `dlls.txt` loader for World of Warcraft on Windows and Linux (Wine / Proton).

## Supported Clients

- **Vanilla 1.12.1** (`WoW.exe`) — includes built-in 1000 Hz timer fix
- **WotLK 3.3.5a** (`Wow.exe`) — e.g. [awesome_wotlk](https://github.com/FrostAtom/awesome_wotlk)
- **Project Epoch** (`Wow.exe`) — e.g. [AwesomeEpoch](https://github.com/thierbig/AwesomeEpoch)

## Features

- **Zero dependencies** — pure Rust (`std` + Win32 `kernel32`/`user32`), no extra DLLs or background threads
- **Non-invasive** — leaves `WoW.exe` untouched on disk
- **No prompts** — no DXVK self-test or `dlls.txt.cache` popups
- **Clean DLL injection** — spawns suspended, loads each entry in `dlls.txt`, calls `Load()` if exported, then resumes and exits
- **Built-in 1000 Hz timer fix (1.12.1)**
  - **Windows:** calibrated TSC (`RDTSC`) via `TimeKeeperThreadProc` stub
  - **Wine / Proton:** `QueryPerformanceCounter` (Linux `CLOCK_MONOTONIC`, stutter-free)

## Usage

- Put `vanillaloader.exe` next to `WoW.exe` / `Wow.exe`
- List DLLs in `dlls.txt` (one per line, `#` for comments):
  ```text
  nampower.dll
  UnitXP_SP3.dll
  ```
- Run `vanillaloader.exe` (or `vanillaloader.exe Wow.exe` if the executable name differs)

### Flags

- `--qpc-timer` — force `QueryPerformanceCounter` timer backend
- `--timer-fix` — force `RDTSC` timer backend
- `--no-timer-fix` — disable timer fix

## Building (Linux)

- Install toolchain:
  ```bash
  sudo pacman -S mingw-w64-gcc
  rustup target add i686-pc-windows-gnu
  ```
- Build (`target/i686-pc-windows-gnu/release/vanillaloader.exe`):
  ```bash
  ./scripts/build-win32.sh
  ```
- Verify:
  ```bash
  cargo fmt --check
  cargo clippy --all-targets -- -D warnings
  cargo clippy --target i686-pc-windows-gnu -- -D warnings
  cargo test
  ```

## License

MIT
