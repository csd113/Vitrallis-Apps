# Review evidence

The PNGs show the actual 480×272 Xvfb window for the staged ARMv7 build.
The icon proof shows the package PNG at 128 and 32 pixels on dark and light
backgrounds. The loopback screenshots contain only generated QA information.

## Recorded runs

- Debian 12 Bookworm, system OpenSSH 9.2p1, SDL 2.26.5, software-only SDL
  presentation. ARMv7 was emulated on an ARM64 host. No physical PocketCHIP
  or live Shell instance was used.
- The official packager produced a stripped ARMv7 hard-float ELF
  (EABI5, VFP register calling convention, glibc symbols through 2.34).
  The executable is 621,744 bytes (607 KiB). Runtime links only system
  SDL2, glibc and the GCC support runtime. The ARMv7 normal Cargo graph
  has 33 third-party crates including the thin SDL bindings and crypto.
- The Xvfb harness passed keyboard-only add/edit/select/delete and common
  terminal controls, pointer navigation, invalid fields, fingerprint match and
  cancellation, wrong and missing secrets, vault reopen/unlock and repeat
  connection, Secret Service across app restart, SSH agent, connection refusal,
  changed-key block, and an interactive remote 14×58 PTY with Ctrl+C.
- Checked the first visible home frame at approximately 235 ms on the ARMv7
  emulator and 78 ms on native AArch64 Linux; samples have a 40 ms polling
  interval. Settled home-screen RSS was 21,688 KiB (12,324 KiB anonymous)
  on ARMv7 emulation and 9,936 KiB (2,216 KiB anonymous) on AArch64.
  RSS includes shared libraries and, on the emulator, emulation overhead.
- The frame-counting test observed zero presentations over two settled
  home-screen seconds and one settled connected-terminal second on ARMv7.
  The home-screen process also accrued zero CPU ticks during that idle window.

The complete suite also passed on the ARMv7 entry reconstructed from the local
catalog pin, in a container with external networking disabled. That separate
run sampled 769 ms to the first visible frame and 23,820 KiB idle RSS. No
existing app's catalog entry changed. The SSH entry's manifest, inventory hashes
and scoped changelog checks passed, as did scoped formatting, strict Clippy,
six Rust tests and three offline Python package tests.

Use the commands in [development.md](../../docs/development.md) to reproduce.
The released Vitrallis Shell 1.0.4 App Center also installed all 24 pinned
files from an isolated HTTPS fixture, opened the installed app, and updated
from a synthetic predecessor under the same publisher while retaining
AppData. It rejected a corrupt executable and an unapproved alternate
source. The tested package bytes are unchanged by the catalog replay.

Performance and physical input on PocketCHIP, real display VSync, and
App Center repair remain unverified.
