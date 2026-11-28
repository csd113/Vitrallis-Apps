# Vitrallis SSH

A small native PocketCHIP SSH client. Save a host once, select it on the
480×272 hosts screen, and choose **Connect**. The session opens an interactive,
color-capable terminal inside the app.

## Quick start

1. Choose **+ Add host**, then enter a label, DNS name or bare IPv4/IPv6 address,
   and username. **Options** exposes the port (normally 22). Choose **Save host**.
2. Select the host and choose **Connect**. The first time, compare the full
   SHA-256 fingerprint with one obtained independently from the server
   administrator. Choose **Trust & connect** only if it matches.
3. Use the PocketCHIP keyboard in the terminal. Type `exit`, or use **End** or
   **F10** to disconnect. **Keys** offers common terminal control keys by touch.
4. From **Manage → Options** you can change the port, set up a remembered
   password, or remove the profile. Removing it does not forget verified host
   keys. Forget its password before changing its host, port, or username.

| Keyboard | Action |
| --- | --- |
| Up / Down | Select a saved host and focus Connect |
| Tab / Shift+Tab | Move forward/back through controls |
| Enter / Space | Activate a focused button. Enter from a normal form field moves focus. Enter in a password or vault form submits it. |
| Ctrl+A, Home, End, Left, Right, Backspace, Delete | Edit the focused field |
| Escape | Cancel a prompt, go back, or exit from the hosts screen |
| F10 | End SSH and return to saved hosts |
| Shift+Page Up / Shift+Page Down | Scroll terminal history, like the mouse wheel |
| Ctrl+C, Tab, arrows, Esc, function keys | Sent to the terminal while connected, except reserved F10 |

Touch or click to select controls and fields. Use the PocketCHIP keyboard to
enter text. Lifting outside the pressed control does not activate it. The VT
display is 58 columns by 14 rows with bounded in-memory scrollback. It supports
common shell/TUI keys, ANSI colors, and box drawing. Glyph coverage is ASCII and
box drawing, with a fallback for other characters. Clipboard escape sequences,
mouse reporting, and terminal window-title changes are not supported.

## Trust and authentication

The app uses the system OpenSSH client for key exchange, verification and
authentication. Trust is scoped to the exact host and port and saved in the
app's private `known_hosts`, separate from the system CLI's file. Changed
keys are blocked. To handle a **verified** planned rotation, close the app,
confirm the new fingerprint independently, then remove only the old entry
with `ssh-keygen -R '[host]:port' -f /absolute/app-data/known_hosts` and
reconnect. There is no ignore-key or auto-accept setting.

OpenSSH tries standard `~/.ssh/id_*` keys and `SSH_AUTH_SOCK` before password
authentication. Password and private-key passphrase prompts are masked and
are drawn separately from terminal output. Credentials are delivered only
to OpenSSH's local AskPass helper after OpenSSH verifies the host. User/site
`ssh_config`, forwarding, proxies, keyboard-interactive authentication, and
remote password change dialogs are deliberately not used. A missing or rejected
saved password can be replaced at the next prompt without changing storage.

## Optional password storage

**Manage → Options → Password storage** offers:

- **Ask when needed** is the default. An entered value is used only in that
  connection and is not remembered.
- **System keyring** uses Linux Secret Service through `secret-tool`. It needs
  an available service and an unlocked collection. If a lookup fails, the app
  prompts. If saving fails, choose a working keyring or opt into the local vault.
  Unlock a temporarily unavailable keyring before forgetting or removing a
  keyring-backed profile so its credential can be removed too.
- **Local vault** is opt-in. Create a distinct, strong passphrase (at least 12
  characters) and confirm it. The app derives a key using Argon2id (19 MiB,
  two passes, one lane) and encrypts each password with XChaCha20-Poly1305 and
  a fresh random nonce. It unlocks once per app session, or until **Lock vault**.
  The passphrase is not recoverable. To reset an unusable vault, forget the
  affected passwords first, close the app, then remove the `vault` file in
  AppData and create a new vault.

OpenSSH and the keyring receive secret data through local pipes, not process
arguments or environment values. The profile index and file names/metadata do
not contain passwords. A remembered password is bound to the saved profile
and its host, port and username. Local processes running as the same OS user
and a compromised OS are outside the app's trust boundary.

## Runtime and data

The catalog payload targets ARMv7 hard-float Linux with glibc 2.36+, SDL 2.26.5+
and OpenSSH 9.2+ (validated on Debian 12 with OpenSSH 9.2p1). On Debian, the
runtime needs `libsdl2-2.0-0` and `openssh-client`. Secret Service and
`libsecret-tools` are optional. The app does not install system packages.
The single package-root `icon.png` supplies the native App Center and
installed launcher icon. Its editable source is `assets/icon.svg`.

App Center provides `VITRALLIS_APP_ID=io.vitrallis.ssh` and
`VITRALLIS_APP_DATA_DIR`. In standalone use, the fallback is
`$HOME/Documents/Vitrallis/AppData/io.vitrallis.ssh`. This private directory
holds `profiles.tsv`, `known_hosts` and encrypted vault files, separate from
read-only app files. The manifest declares network and app data access, but
does not use audio. The renderer uses one complete SDL backbuffer frame with
VSync when supported and falls back to software. Set `SDL_RENDER_DRIVER=software` for an explicitly
software-only display. The home screen sleeps
between events. Active terminal presentation is capped at 40 frames/sec
even without VSync. There is no telemetry, server probing or auto-connect.

Build with Rust 1.85+ and the matching SDL development package with
`pkg-config`. Debian 12 ARMv7 and Xvfb checks, commands, and review limits are
described in [development.md](docs/development.md). Real PocketCHIP scanout,
touch and Shell App Center lifecycle remain unverified.
