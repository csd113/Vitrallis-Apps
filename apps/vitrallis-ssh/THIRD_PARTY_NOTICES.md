# Third-party notices

- SDL2 Rust bindings, terminal parsing, RustCrypto, randomness and support
  crates are pinned by name, version, registry and checksum in `Cargo.lock`.
  The ARMv7 dependency notices and license texts are reproduced in
  `THIRD_PARTY_LICENSES.txt`, together with those for the Rust 1.100.0
  standard library. The packager copied no bundled SDL C library.
- SDL2 and OpenSSH are system prerequisites, not redistributed by this app.
  The optional Linux Secret Service helper is also a system dependency.
- The embedded glyph tiles use DejaVu fonts 2.37 (Debian bookworm
  `fonts-dejavu-core`), under the terms in `assets/FONT-LICENSE.txt`.
  The icon and code written for Vitrallis SSH are original project assets.
