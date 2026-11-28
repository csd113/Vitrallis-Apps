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
  Runtime links system SDL2, glibc and the GCC support runtime.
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

Use the commands in [development.md](../../docs/development.md) to reproduce.
Performance and physical input on PocketCHIP, real display VSync, and the
App Center install/update/repair and installed launcher path remain unverified.
