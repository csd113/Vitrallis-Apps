# Places for PocketCHIP

**0.12.0** · `io.vitrallis.liminalrust` · native Rust · PocketCHIP ARMv7.
[Release notes](CHANGELOG.md).

A first-person walking game for the 480 × 272 PocketCHIP. Start with Places Demo
or pick one of three new environments in **Level Select**:

| Level | What to look for |
| --- | --- |
| **Office After Hours** | A yellow-wallpaper maze with a vending bay, an oversized conference table, and loops between the locked-down offices. Look for the cool-lit metal entrances to the final room. |
| **The House That Shrunk** | A miniature kitchen, a living room built for giants, and a laundry detour that makes the way to the warm back room feel backward. |
| **Closing Time at the Pool** | A wet basin, a raised walkway, and a ramp down to a utility room that doesn't belong. |

Each new level has three static Spooner-Man sightings. Stand on the striped
finish marker to see **Level Complete**. Return through the pause menu to play
another level.

## Install and update

Open App Center in Vitrallis Shell, refresh the catalog, and locate **Places**.
Use **Install** or **Update** as offered by App Center. Keep the existing catalog
origin and app source for an in-place update. App Center can reject a publisher
source change even when the app ID stays the same. If the new version is not
offered as an update, keep your existing installation.

App Center's ARMv7 launcher selects the package's
`bin/armv7-unknown-linux-gnueabihf/app`. The launch path needs **X11**, the
system **SDL2 2.32** library, **EGL/OpenGL ES 2.0**, **Mali-400/Lima**, and glibc
2.36 or later. The handheld build explicitly requests an accelerated EGL visual
and checks the actual SDL driver, GL version, and renderer name before drawing.
It will report a startup error instead of falling back to desktop GL or a
software renderer. Set `LIMINAL_VERBOSE=1` on a development launch for
`GL_VENDOR`, `GL_RENDERER`, `GL_VERSION`, and GLSL details. The desktop
development build retains its desktop GL fallback.

Settings, user levels, pending imports, and the lightmap cache stay under
`VITRALLIS_APP_DATA_DIR`, normally
`~/Documents/Vitrallis/AppData/io.vitrallis.liminalrust`. Updates and normal
uninstall preserve this directory. Standalone validation can use
`LIMINAL_STATE_ROOT` if the launcher variable is absent. The path must be
absolute, private (0700), and outside the package.

## Build and play your own level

1. Open **Build Level** on the title screen for the link and QR. On a computer,
   download or copy the single [portable HTML editor](tools/level-editor/index.html)
   and open it in a browser. GitHub shows the file source, so use its download
   action or download the repository ZIP and open
   `apps/places-pocketchip/tools/level-editor/index.html`. No install, internet
   connection, or third-party service is needed. The LAN import page also
   serves that same file while pairing is open.
2. Use **Room** and **Wall** to make a plan. Put doors in the walls, add lights
   and props, and place the **Spawn** on open floor. Inspect both the plan and
   the 3D preview, then use **Save** to validate and export the `.json` level.
   The portable editor supports the normal plan format. It does not preserve
   stairs, ramps, raised floors or finish markers from advanced shipped maps.
3. To transfer over a trusted Wi-Fi or LAN, choose **Import Level** on the
   PocketCHIP. Open the displayed HTTP address or scan its QR from a phone or
   computer on the same local subnet. Drag in the file or use the picker.
   The temporary page accepts one valid JSON file, at most 1 MiB, and closes
   after success, Escape, leaving the screen, or three minutes. It never
   replaces another level. The pairing URL is private to the current session.
4. To transfer offline, copy the export into
   `~/Documents/Vitrallis/AppData/io.vitrallis.liminalrust/import/`. On the
   device choose **Level Select → Import Levels**, then select the new level.
   The offline path also supports existing `.zip` level packs.

LAN import binds an assigned private or IPv4 link-local address, never all
interfaces. It prefers Wi-Fi. If multiple interfaces are active, a standalone
launch may set `PLACES_IMPORT_BIND` to the PocketCHIP's intended private IPv4
address. The game does not listen until **Import Level** is selected.

## Controls

Menus use **W/S** or **Up/Down** to select, **Enter** to activate, and **Esc** to
go back. In **What's New**, use **W/S** or **Up/Down** to scroll the bundled
notes. Settings values use **A/D** or **Enter**. Gameplay defaults:

| Action | Key |
| --- | --- |
| Walk forward/back | W / S |
| Strafe left/right | A / D |
| Look up/down | Up / Down |
| Look left/right | Left / Right |
| Pause, then exit through the menu | Esc |
| Performance overlay | - |

Use **Settings → Controls** to rebind all eight movement and look controls, or
**Restore Defaults** to recover the key map.

## Develop and check the package

Use the pinned Rust **1.100.1** toolchain, system SDL2 development headers and
`pkg-config`. From this app directory run:

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings -D clippy::all -D clippy::pedantic -D clippy::nursery -D clippy::cargo
cargo test --locked --workspace --all-features
node tools/levels/export_maps.cjs --check
python3 -B tools/level-editor/build_portable.py --check
```

Keep Cargo target and intermediate directories outside the package. Build the
ARMv7 hard-float release with an SDL2 ARM sysroot matching the device, Zig and
cargo-zigbuild. The app target config selects Cortex-A8; the GNU libc baseline
is 2.36. Only its final executable is staged at the manifest path. From the
repository root validate it with
`python3 -B tools/validate_catalog.py --package apps/places-pocketchip`.
Cross-compilation and ELF inspection do not verify a physical GPU, controls,
frame rate, or App Center update.

Project code and art use [MIT](LICENSE). Preserve the
[dependency notices](THIRD_PARTY_NOTICES.md) and collected upstream texts.
