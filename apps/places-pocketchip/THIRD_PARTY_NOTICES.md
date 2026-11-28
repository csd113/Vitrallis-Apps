# PocketCHIP Places dependency notices

Audit date **2026-11-27**, package **0.12.0**, ARMv7 GNU/Linux.
Project code and artwork use [MIT](LICENSE). External dependencies retain
upstream terms. The [collected texts](THIRD_PARTY_LICENSES.txt) include current
and historical notices. Text IDs below are the first 16 hex digits of the
referenced upstream file's SHA-256.

## Locked ARMv7 Cargo packages

The following inventory comes from the locked dependency graph filtered for
`armv7-unknown-linux-gnueabihf`, including build-time packages. MIT is selected
where offered as an alternative, and both terms are retained for AND
expressions. Listing a package is not a statement that every component is
linked into the payload.

SDL2 is supplied dynamically by the device through `use-pkgconfig`. The app
does not bundle SDL2, system EGL/GLES, or an operating-system library.

| Crate | Locked version | Declared terms | Selected terms | Text IDs |
| --- | --- | --- | --- | --- |
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| bitflags | 1.3.2 | MIT/Apache-2.0 | MIT | 6485b8ed310d3f03 |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | MIT | 6485b8ed310d3f03 |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | MIT | 378f5840b258e277 |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 | MIT | 61d383b05b87d78f |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | MIT | 7365cc8878a1d7ce |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 | MIT | c77a4cf9da729987 |
| flate2 | 1.1.11 | MIT OR Apache-2.0 | MIT | 025436edff4cfcdd |
| getrandom | 0.4.3 | MIT OR Apache-2.0 | MIT | 523a42c25d245dde |
| glam | 0.34.3 | MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| glow | 0.18.0 | MIT OR Apache-2.0 OR Zlib | MIT | 30fefc3a7d6a0041 |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 | MIT | ff8f68cb076caf8c |
| if-addrs | 0.15.0 | MIT OR BSD-3-Clause | MIT | 3990ddb78a5a2cfd |
| indexmap | 2.14.2 | Apache-2.0 OR MIT | MIT | ecc269ef87fd38a1 |
| itoa | 1.0.19 | MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| lazy_static | 1.5.1 | MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| libc | 0.2.191 | MIT OR Apache-2.0 | MIT | 123a331b5dbf04c3 |
| memchr | 2.8.3 | Unlicense OR MIT | MIT | 0f96a83840e146e4 |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 | MIT | 799e9ca9d179295e |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 | MIT | 799e9ca9d179295e |
| pkg-config | 0.3.34 | MIT OR Apache-2.0 | MIT | 378f5840b258e277 |
| png | 0.18.1 | MIT OR Apache-2.0 | MIT | eaf40297c75da471 |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| qrcode | 0.15.0 | MIT OR Apache-2.0 | MIT | 7f865e72ab3644ea |
| quote | 1.0.47 | MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| sdl2 | 0.38.1 | MIT | MIT | df7af208e28b219a |
| sdl2-sys | 0.38.1 | MIT AND Zlib | MIT AND Zlib | df7af208e28b219a, 9928507f684c1965 |
| serde | 1.0.229 | MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| serde_core | 1.0.229 | MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| serde_derive | 1.0.229 | MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| serde_json | 1.0.154 | MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| simd-adler32 | 0.3.10 | MIT | MIT | 42a35170233e83e1 |
| syn | 3.0.10 | MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| typed-path | 0.13.0 | MIT OR Apache-2.0 | MIT | 23f18e03dc49df91 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | MIT AND Unicode-3.0 | 23f18e03dc49df91, f7db81051789b729 |
| version-compare | 0.1.1 | MIT | MIT | cedfcc7ace1639ad |
| zip | 9.4.1 | MIT | MIT | 58545fed1565e42d |
| zlib-rs | 0.6.9 | Zlib | Zlib | e72111c52b7d96eb |
| zmij | 1.0.23 | MIT | MIT | 23f18e03dc49df91 |

## Rust 1.100.1 standard library

The payload uses Rust 1.100.1 (commit `20ddd01716a87c0fcf06ae4752d85a4abc15bcdf`).
The [official toolchain copyright and license report](RUST-STANDARD-LIBRARY-NOTICES.html.gz)
is bundled as a gzip archive of the exact toolchain file. Decompress it and
open the HTML in a browser. It covers the distributed standard
library, compiler-builtins and its included notices across targets. Inclusion
does not imply all of the listed source components are linked in this payload.

## Offline browser editor

The portable editor embeds the checked-in JSZip 3.10.1 browser distribution
under its MIT option (Text ID 566c953c6090b121), including its embedded pako 1.x code under
MIT (upstream pako 1.0.11 text, Text ID a04665b3b2de56c6). The JSZip distribution's header
notice is intact.
