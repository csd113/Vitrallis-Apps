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

Places for PocketCHIP 0.12.0 is built and distributed from **csd113/Vitrallis-Apps**.
App Center's Install and Update are available only when the catalog enables them.
The 0.12.0 source transition is not a verified managed install or update.
An older App Center receipt can pin the old publisher even though the app ID is
still `io.vitrallis.liminalrust`. For those installations there is no supported
in-place source migration in this repository. Do not edit receipts or change
source trust to force the update. Automatic migration would require support
from a separate App Center release.

### Standalone install or migration

Use a PocketCHIP-specific release archive and its `SHA256SUMS` from
[Vitrallis-Apps Releases](https://github.com/csd113/Vitrallis-Apps/releases).
Put both files in the same directory. From a PocketCHIP X11 terminal:

```sh
sha256sum -c SHA256SUMS
```

Only continue if the archive is reported as OK. Extract it to a new folder
outside `~/Documents/Vitrallis/Apps`. Keep your old installation unchanged.

For a fresh standalone install, use a private directory for game data:

```sh
places_data="$HOME/Documents/Places-PocketCHIP-data"
(umask 077 && mkdir "$places_data")
```

To carry over an older managed install, quit Places first and use this
command **instead** of the `mkdir`. It copies the old AppData into a new
private directory, leaving the existing app and saves untouched:

```sh
places_data="$HOME/Documents/Places-PocketCHIP-data"
places_old="$HOME/Documents/Vitrallis/AppData/io.vitrallis.liminalrust"
[ ! -e "$places_data" ] && [ ! -L "$places_data" ] &&
    [ -d "$places_old" ] && [ ! -L "$places_old" ] &&
    (umask 077 && cp -R "$places_old" "$places_data" && chmod 700 "$places_data")
```

If either setup command fails, stop and pick a new directory or verify the
original AppData path. In the extracted package directory, launch:

```sh
env -u VITRALLIS_APP_DIR -u VITRALLIS_APP_DATA_DIR \
    LIMINAL_STATE_ROOT="$places_data" ./bin/armv7-unknown-linux-gnueabihf/app
```

A standalone install does not register with App Center. New progress is written
to the standalone copy and is not synchronized back to the old installation.
For future standalone versions, extract new package files to another empty
directory and point them at the same private standalone data directory.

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
   download `places-pocketchip-level-editor.html` from the same
   [PocketCHIP release](https://github.com/csd113/Vitrallis-Apps/releases) and
   open it in a browser. You can also open
   [the same HTML](tools/level-editor/index.html) inside the standalone archive.
   GitHub serves the standalone HTML as a download. After downloading, no
   installation, network, or third-party service is needed. The LAN import page also
   serves that same file while pairing is open. Browser and map build inputs
   are part of this package under `tools/level-editor/base/`.
2. Use **Room** and **Wall** to make a plan. Put doors in the walls, add lights
   and props, and place the **Spawn** on open floor. Inspect both the plan and
   the 3D preview, then choose **Check level** and **Export JSON**.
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
