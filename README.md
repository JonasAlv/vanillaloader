# vanillaloader

A minimal, zero-dependency 32-bit Win32/Wine `dlls.txt` chainloader for World of Warcraft 1.12.1 (`WoW.exe`), WotLK 3.3.5a (`Wow.exe`), and Project Epoch.

Built for Linux (`umu-run`, Steam Proton, `wine-cachyOS`, Wine) and Windows as a lightweight alternative to `VanillaFixes.exe` — without DXVK self-tests or `dlls.txt.cache` consent prompts, and with a built-in 1000 Hz Vanilla 1.12.1 timer fix (calibrated TSC on Windows, stutter-free `QueryPerformanceCounter` on Wine/Proton).

## Features

- **Zero dependencies:** Pure Rust (`std` + Win32 `kernel32`/`user32` FFI).
- **Non-invasive:** Leaves `WoW.exe` completely unmodified so launcher checksum verification stays clean.
- **Simple `dlls.txt` format:** Reads `dlls.txt` from the game directory, ignoring blank lines, `#` comments, and case-insensitive duplicates.
- **Built-in 1.12.1 timer fix (1000 Hz on both Windows and Linux/Wine/Proton):**
  - On **Windows**, calibrates WoW's internal TSC timer against `QueryPerformanceCounter` via a small `TimeKeeperThreadProc` stub (same math as `VanillaFixes`, no extra DLL or background thread).
  - On **Wine / Proton**, patches `OsGetAsyncTimeClocks` to read `QueryPerformanceCounter` directly (Linux `CLOCK_MONOTONIC` via vDSO — 1000 Hz with zero `Sleep(500)` calibration and zero stutters).
  - Gracefully no-ops on WotLK 3.3.5a / Project Epoch.
- **Multi-client support:** Works with Vanilla 1.12.1, WotLK 3.3.5a (including `AwesomeWotlkLib.dll` from [awesome_wotlk](https://github.com/FrostAtom/awesome_wotlk)), and Project Epoch (`AwesomeWotlkLib.dll` from [AwesomeEpoch](https://github.com/thierbig/AwesomeEpoch)).
- **Clean injection:** Spawns `WoW.exe` with `CREATE_SUSPENDED`, injects each DLL via `VirtualAllocEx` → `WriteProcessMemory` → `CreateRemoteThread(LoadLibraryA)`, calls exported `Load()` if present, then calls `ResumeThread` and exits.

## Usage

1. Place `vanillaloader.exe` in your WoW 1.12.1, WotLK 3.3.5a, or Project Epoch folder next to `WoW.exe` / `Wow.exe`.
2. Create or edit `dlls.txt` in the same folder:
   ```text
   # Enabled DLL mods (one per line)
   nampower.dll
   UnitXP_SP3.dll
   # Or on WotLK 3.3.5a / Project Epoch:
   # AwesomeWotlkLib.dll
   ```
3. Run `vanillaloader.exe` (or `vanillaloader.exe Wow.exe` on Linux/Wine so the filename casing matches).

### Timer fix flags

- **Default (no flag):** TSC timer fix on Windows; QPC timer fix on Wine/Proton.
- **`--qpc-timer`:** Force the `QueryPerformanceCounter` backend on Windows or Wine/Proton.
- **`--timer-fix`:** Force the `RDTSC` backend on Windows or Wine/Proton.
- **`--no-timer-fix`:** Disable the timer fix completely.

## Building on Linux (CachyOS / Arch)

Install the 32-bit MinGW toolchain and Rust target:

```bash
sudo pacman -S mingw-w64-gcc
rustup target add i686-pc-windows-gnu
```

Build the 32-bit Windows binary:

```bash
./scripts/build-win32.sh
```

Output: `target/i686-pc-windows-gnu/release/vanillaloader.exe`

## Verification

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --target i686-pc-windows-gnu -- -D warnings
cargo test
```

## License

MIT
