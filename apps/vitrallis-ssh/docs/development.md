# Development and verification

The package uses the Vitrallis manifest v1 native Rust adapter. The published
entry is `bin/armv7-unknown-linux-gnueabihf/app` with Git mode `100755`.
No compiler, Python, GUI asset loader, or separate terminal emulator is
required to run it. The app embeds the raster font tiles and uses system
SDL2. OpenSSH is the only SSH implementation. The app keeps no runtime log.

## Reproduce the package and graphical checks

From the catalog checkout, build a disposable Debian 12 QA environment:

```sh
docker build --platform linux/arm/v7 -t vitrallis-ssh-qa:armv7 \
  -f apps/vitrallis-ssh/tests/Dockerfile apps/vitrallis-ssh/tests
scratch=$(mktemp -d)
docker run --rm --platform linux/arm/v7 \
  -v "$PWD:/work:ro" -v "$scratch:/qa" vitrallis-ssh-qa:armv7 \
  python3 tools/build_rust_app.py --source apps/vitrallis-ssh \
    --output /qa/ssh-stage --target armv7-unknown-linux-gnueabihf
docker run --rm --platform linux/arm/v7 \
  -v "$PWD:/work:ro" -v "$scratch:/qa" vitrallis-ssh-qa:armv7 \
  bash -ec 'cc -shared -fPIC -o /qa/frames.so apps/vitrallis-ssh/tests/frame_count.c -ldl
    dbus-run-session -- xvfb-run -a -s "-screen 0 480x272x24" \
      python3 -u apps/vitrallis-ssh/tests/loopback_gui.py \
      /qa/ssh-stage/bin/armv7-unknown-linux-gnueabihf/app \
      --evidence /qa/screens --frame-counter /qa/frames.so'
python3 tools/validate_catalog.py --package apps/vitrallis-ssh
```

The harness generates test keys and passwords in an isolated container, creates
its own loopback-only OpenSSH server and SSH agent, and supplies App Center's
AppData/identity environment to the native entry. It drives the actual SDL
window with keyboard and pointer events and checks rendered text and server
outcomes. It needs root **inside the disposable container** to create and delete
a temporary fixture account. Do not run it on a real device or against a real
SSH host. It neither publishes the catalog nor copies test credentials to the
source tree.

To retest the pinned catalog entry rather than a fresh source build, run
`python3 apps/vitrallis-ssh/tests/stage_catalog.py /absolute/fresh/path`.
It checks the native manifest and every SSH inventory digest against the source
commit, marks the package read-only, and prints the ARM entry path to pass to
the same harness. No remote repository is required.

For a source-only host check, install SDL2 development headers and set
`CARGO_TARGET_DIR` outside this package. Run `cargo fmt --all --check`,
`cargo test --locked`, and the catalog's strict Clippy command from
[the testing guide](../../../docs/testing.md#native-rust-application-checks).
On macOS, point `PKG_CONFIG_PATH` to your SDL2 `lib/pkgconfig` directory if
needed. The catalog ships only the ARMv7 GNU/Linux binary.

## Publication boundary

Catalog pins are generated from the source commit, then recorded separately.
The entry remains installation-disabled until the live App Center path is
verified, including installer, launcher, update/repair, and return to Shell.
Xvfb and the emulated ARM runtime do not measure physical touch, scanout,
VSync, or the PocketCHIP's actual speed.
