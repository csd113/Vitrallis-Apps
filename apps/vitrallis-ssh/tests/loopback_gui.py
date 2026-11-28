"""Run only in a disposable Debian container with Xvfb and a root test user.

Uses the installed binary, a new loopback-only sshd, X11 input, and ephemeral
credentials. No network SSH target, fixture password, or real agent is used.
"""
import argparse
from contextlib import ExitStack
import ctypes as C
from pathlib import Path
import os
import secrets
import signal
import socket
import struct
import subprocess as sp
import tempfile
import time

from PIL import Image

APP = Path(__file__).resolve().parents[1]
INK = (238, 248, 248)
MINT = (104, 229, 193)
MUTED = (167, 192, 203)
WARN = (255, 183, 157)
TITLE = (24, 25, "title")
BODY = (18, 18, "body")
TERM = (8, 16, "terminal")


def run(*cmd, **kw):
    return sp.run(cmd, check=True, **kw)


def quiet(*cmd, **kw):
    return run(*cmd, stdout=sp.DEVNULL, stderr=sp.DEVNULL, **kw)


def capture():
    data = sp.check_output(("xwd", "-root", "-silent"))
    head = struct.unpack(">25I", data[:100])
    off = head[0] + head[19] * 12
    assert (head[4], head[5], head[7], head[11]) == (480, 272, 0, 32), head
    return Image.frombytes("RGB", (480, 272), data[off:], "raw", "BGRX", head[12])


def text_pixels(text, font):
    w, h, name = font
    glyphs = (APP / "assets" / f"{name}.mask").read_bytes()
    stride = 1 + w * h // 2
    x0 = 0
    for c in text:
        at = (ord(c) - 32) * stride
        for y in range(h):
            for x in range(w):
                i = y * w + x
                pair = glyphs[at + 1 + i // 2]
                if (pair >> 4 if i % 2 == 0 else pair & 15) == 15:
                    yield x0 + x, y
        x0 += glyphs[at]


def width(text, font):
    w, h, name = font
    glyphs = (APP / "assets" / f"{name}.mask").read_bytes()
    return sum(glyphs[(ord(ch) - 32) * (1 + w * h // 2)] for ch in text)


def visible(image, text, font, x, y, color=INK):
    points = list(text_pixels(text, font))
    pixels = image.load()
    return len(points) > 0 and sum(pixels[x + dx, y + dy] == color for dx, dy in points) >= len(points) * 0.92


def wait_for(description, fn, last=None, timeout=12):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        if result := fn():
            return result
        time.sleep(0.04)
    if last is not None:
        capture().save(last / "failure.png")
    raise AssertionError(description)


class Gui:
    def __init__(self, evidence, runtime):
        self.evidence = evidence
        self.runtime = runtime
        self.xdo = C.CDLL("libxdo.so.3")
        self.xdo.xdo_new.restype = C.c_void_p
        self.xdo.xdo_enter_text_window.argtypes = (C.c_void_p, C.c_ulong, C.c_char_p, C.c_uint)
        self.ctx = self.xdo.xdo_new(None)
        assert self.ctx

    def key(self, *keys):
        run("xdotool", "key", "--clearmodifiers", "--delay", "22", *keys)

    def click(self, x, y):
        run("xdotool", "mousemove", str(x), str(y), "click", "1")

    def type(self, text):
        # Use libxdo directly. A generated secret never goes in a CLI argument.
        assert self.xdo.xdo_enter_text_window(self.ctx, 0, text.encode(), 2200) == 0

    def expect(self, text, font, pos, color=INK, screenshot=None):
        def poll():
            image = capture()
            return image if visible(image, text, font, *pos, color) else None

        image = wait_for(f"Missing UI text: {text}", poll, self.runtime)
        if screenshot and self.evidence:
            image.save(self.evidence / f"{screenshot}.png")
        return image

    def title(self, text, screenshot=None):
        self.expect(text, TITLE, (16, 24), screenshot=screenshot)

    def terminal_line(self, text, screenshot=None):
        def poll():
            image = capture()
            return image if any(
                visible(image, text, TERM, 8, 40 + 16 * row) for row in range(14)
            ) else None

        image = wait_for(f"Missing terminal output: {text}", poll, self.runtime)
        if screenshot and self.evidence:
            image.save(self.evidence / f"{screenshot}.png")

    def home(self, screenshot=None):
        self.expect("Vitrallis SSH", TITLE, (54, 12), screenshot=screenshot)

    def options(self):
        self.key("shift+Tab", "Return", "shift+Tab", "shift+Tab", "Return")
        self.title("Host options")

    def passwords(self):
        self.options()
        self.key("Tab", "Return")
        self.title("Password storage")


def child(args, stack, **kw):
    proc = sp.Popen(args, start_new_session=True, **kw)

    def stop():
        try:
            os.killpg(proc.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        try:
            proc.wait(timeout=3)
        except sp.TimeoutExpired:
            os.killpg(proc.pid, signal.SIGKILL)
            proc.wait(timeout=3)

    stack.callback(stop)
    return proc


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("entry", type=Path, help="absolute or relative installed native entry")
    ap.add_argument("--evidence", type=Path)
    ap.add_argument("--frame-counter", type=Path, help="optional compiled frame_count.so")
    args = ap.parse_args()
    entry = args.entry.resolve()
    evidence = args.evidence.resolve() if args.evidence else None
    if evidence:
        evidence.mkdir(parents=True, exist_ok=True)
    assert os.getuid() == 0 and Path("/.dockerenv").exists(), "Use a disposable Docker container"
    assert os.environ.get("DISPLAY"), "Run under Xvfb at 480x272x24"
    username = "vsshqa"
    password = secrets.token_hex(12)
    passphrase = secrets.token_hex(16)
    keyring_passphrase = secrets.token_hex(16)

    with tempfile.TemporaryDirectory(prefix="vssh-qa-") as tmp, ExitStack() as stack:
        runtime = Path(tmp)
        gui = Gui(evidence, evidence or runtime)
        app_data = runtime / "AppData"
        fixture = runtime / "fixture"
        fixture.mkdir()
        keyring_dir = runtime / "keyring"
        keyring_dir.mkdir(mode=0o700)
        keyring_env = dict(os.environ, XDG_DATA_HOME=str(keyring_dir), XDG_RUNTIME_DIR=str(keyring_dir))
        quiet("gnome-keyring-daemon", "--unlock", "--components=secrets", env=keyring_env,
              input=(keyring_passphrase + "\n").encode())

        quiet("useradd", "-m", "-s", "/bin/bash", username)
        stack.callback(lambda: quiet("userdel", "-r", username))
        quiet("chpasswd", input=f"{username}:{password}\n".encode())
        Path("/run/sshd").mkdir(exist_ok=True)
        for key in ("host1", "host2", "client"):
            quiet("ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", str(fixture / key))
        home = Path(f"/home/{username}")
        (home / ".ssh").mkdir(mode=0o700)
        (home / ".ssh/authorized_keys").write_bytes((fixture / "client.pub").read_bytes())
        quiet("chown", "-R", f"{username}:{username}", str(home / ".ssh"))
        agent_sock = runtime / "agent"
        child(("/usr/bin/ssh-agent", "-D", "-a", str(agent_sock)), stack, stdout=sp.DEVNULL, stderr=sp.DEVNULL)
        wait_for("SSH agent did not start", agent_sock.exists)
        agent_env = dict(keyring_env, SSH_AUTH_SOCK=str(agent_sock))
        quiet("ssh-add", str(fixture / "client"), env=agent_env)

        with socket.socket() as bind:
            bind.bind(("127.0.0.1", 0))
            port = bind.getsockname()[1]
        server_log = runtime / "sshd.log"

        def server(key):
            config = fixture / "sshd_config"
            config.write_text(f"""
Port {port}
ListenAddress 127.0.0.1
HostKey {fixture / key}
PidFile {runtime / 'sshd.pid'}
PasswordAuthentication yes
PubkeyAuthentication yes
KbdInteractiveAuthentication no
UsePAM no
PermitRootLogin no
AllowUsers {username}
PrintMotd no
LogLevel VERBOSE
""")
            expected = f"Server listening on 127.0.0.1 port {port}"
            previous = server_log.read_text().count(expected) if server_log.exists() else 0
            sshd = child(("/usr/sbin/sshd", "-D", "-f", str(config), "-E", str(server_log)), stack)
            wait_for("sshd not listening", lambda: server_log.exists()
                     and server_log.read_text().count(expected) > previous)
            return sshd

        sshd = server("host1")
        expected = sp.check_output(("ssh-keygen", "-lf", str(fixture / "host1.pub")), text=True).split()[1]

        frames = open(runtime / "frames", "ab", buffering=0)
        stack.callback(frames.close)

        def start(agent=False):
            env = dict(agent_env if agent else keyring_env, VITRALLIS_APP_ID="io.vitrallis.ssh",
                       VITRALLIS_APP_DIR=str(entry.parents[2]),
                       VITRALLIS_APP_DATA_DIR=str(app_data), SDL_RENDER_DRIVER="software")
            if not agent:
                env.pop("SSH_AUTH_SOCK", None)
            log = open(runtime / f"app-{time.monotonic_ns()}.log", "wb")
            stack.callback(log.close)
            passed = ()
            if args.frame_counter:
                passed = (frames.fileno(),)
                env.update(LD_PRELOAD=str(args.frame_counter.resolve()), VSSH_QA_FRAMES_FD=str(frames.fileno()))
            started = time.monotonic()
            process = child((str(entry),), stack, cwd=fixture, env=env, stdout=log, stderr=log, pass_fds=passed)
            gui.home()
            elapsed = time.monotonic() - started
            window = sp.check_output(("xdotool", "search", "--onlyvisible", "--name", "^Vitrallis SSH$"), text=True).splitlines()[0]
            assert int(sp.check_output(("xdotool", "getwindowpid", window), text=True)) == process.pid
            return process, elapsed

        app, start_time = start()
        gui.key("Return")
        gui.title("Add host")
        gui.type("Lab")
        gui.key("Tab")
        gui.type("-oProxyCommand")
        gui.key("Tab")
        gui.type(username)
        gui.key("shift+Tab", "shift+Tab", "shift+Tab", "Return")
        gui.expect("Use a DNS name", BODY, (16, 199), WARN)
        gui.key("Tab", "Tab", "ctrl+a")
        gui.type("127.0.0.1")
        gui.key("shift+Tab", "shift+Tab", "shift+Tab", "Return")
        gui.title("Host options")
        gui.key("ctrl+a")
        gui.type("65536")
        gui.key("shift+Tab", "Return")
        gui.expect("Use port 1-65535.", BODY, (16, 199), WARN)
        gui.key("Tab", "ctrl+a")
        gui.type(str(port))
        gui.key("shift+Tab", "Return")
        gui.home()
        assert f"\tLab\t127.0.0.1\t{username}\t{port}\tprompt" in (app_data / "profiles.tsv").read_text()

        gui.key("shift+Tab", "Return")
        gui.title("Edit host")
        gui.key("ctrl+a")
        gui.type("Loopback lab")
        gui.key("shift+Tab", "Return")
        gui.home("hosts-480x272")
        assert "\tLoopback lab\t" in (app_data / "profiles.tsv").read_text()
        print("Keyboard add, invalid host/port recovery, edit and persistence passed.")

        gui.key("Return")
        gui.title("Verify server identity", "trust-480x272")
        gui.expect(expected, TERM, (16, 95), MINT)
        gui.key("Return")  # Cancel is default focus.
        gui.home()
        assert (app_data / "known_hosts").stat().st_size == 0
        assert "password for" not in server_log.read_text()
        gui.key("Return")
        gui.title("Verify server identity")
        gui.key("Tab", "Return")
        gui.title("Enter SSH password")
        def selected_ssh():
            for process in Path("/proc").glob("[0-9]*"):
                try:
                    cmdline = (process / "cmdline").read_bytes()
                except (FileNotFoundError, ProcessLookupError, PermissionError):
                    continue
                argv = cmdline.split(b"\0")
                if b"/usr/bin/ssh" in argv and b"StrictHostKeyChecking=ask" in argv:
                    assert password.encode() not in cmdline
                    return process
            return None

        process = wait_for("No app-owned OpenSSH process found", selected_ssh, gui.runtime)
        assert password.encode() not in (process / "environ").read_bytes()
        gui.type(secrets.token_hex(12))
        gui.key("Return")
        wait_for("Server did not reject a bad password", lambda: "Failed password" in server_log.read_text())
        gui.title("Try SSH password again")
        gui.type(password)
        gui.key("Return")
        wait_for("Server did not accept manual password", lambda: "Accepted password" in server_log.read_text(), gui.runtime)
        print("First-use fingerprint and safe cancellation passed. Wrong password recovered.")

        def interactive(screenshot=None):
            gui.expect("Keys", BODY, (328 + (64 - width("Keys", BODY)) // 2, 10), MUTED)
            time.sleep(0.15)
            if screenshot:
                gui.key("ctrl+l")
            gui.type("""printf 'VSSH-QA:%s:%s\\n' "$(stty size)" "$(test -t 0 && printf PTY)" """.strip())
            gui.key("Return")
            gui.terminal_line("VSSH-QA:14 58:PTY", screenshot=screenshot)

        interactive("terminal-480x272")
        if args.frame_counter:
            time.sleep(0.3)
            count = frames.tell()
            time.sleep(1)
            assert count > 0 and count == frames.tell(), "idle terminal redrew"
            print("SDL_RenderPresent count over 1s settled terminal idle: 0.")
        gui.type("sleep 60")
        gui.key("Return", "ctrl+c")
        gui.type("printf 'INTERRUPTED\\n'")
        gui.key("Return")
        gui.terminal_line("INTERRUPTED")
        gui.key("F10")
        gui.home()
        host_bytes = (app_data / "known_hosts").read_bytes()
        assert host_bytes.startswith(b"|1|")
        print("Interactive terminal displayed output at 14x58, owned a PTY and handled Ctrl+C.")

        # Pointer/touch-style press, release, and settings navigation.
        gui.click(210, 247)
        gui.title("Edit host")
        gui.click(210, 247)
        gui.title("Host options")
        gui.click(100, 133)
        gui.title("Password storage")
        gui.click(358, 141)
        gui.title("Create local vault")
        gui.type(passphrase)
        gui.key("Tab")
        gui.type(passphrase)
        gui.key("Return")
        gui.title("Remember SSH password")
        gui.type(password)
        gui.key("Return")
        gui.expect("Password remembered", BODY, (16, 199), WARN)
        assert "\tvault\n" in (app_data / "profiles.tsv").read_text()
        sealed = next(app_data.glob("vault-*.sealed"))
        assert len(sealed.read_bytes()) > 40 and password.encode() not in sealed.read_bytes()
        assert all(p.stat().st_mode & 0o077 == 0 for p in app_data.iterdir())
        gui.key("Escape", "Escape", "Escape")
        gui.home()
        for number in range(2, 4):
            gui.key("Return")
            wait_for("Saved password did not connect without a prompt",
                     lambda: server_log.read_text().count("Accepted password") >= number)
            interactive()
            gui.key("F10")
            gui.home()
        gui.key("Escape")
        assert app.wait(timeout=3) == 0

        app, _ = start()
        gui.key("Return")
        gui.title("Unlock local vault")
        gui.type(secrets.token_hex(16))
        gui.key("Return")
        gui.expect("Vault is unreadable", BODY, (16, 199), WARN)
        gui.type(passphrase)
        gui.key("Return")
        wait_for("Vault unlock did not connect", lambda: server_log.read_text().count("Accepted password") >= 4, gui.runtime)
        interactive()
        gui.key("F10")
        gui.home()
        sealed.unlink()
        gui.key("Return")
        gui.title("Enter SSH password")
        gui.expect("Saved password unavailable.", BODY, (16, 199), WARN)
        gui.type(password)
        gui.key("Return")
        wait_for("Manual password fallback did not connect", lambda: server_log.read_text().count("Accepted password") >= 5)
        gui.key("F10")
        gui.home()
        print("Vault encryption, repeated one-click, wrong unlock, restart unlock and missing secret passed.")

        gui.passwords()
        gui.click(386, 247)
        gui.expect("Password forgotten.", BODY, (16, 199), WARN)
        gui.click(118, 140)
        gui.title("Remember SSH password")
        gui.type(password)
        gui.key("Return")
        gui.expect("Password remembered", BODY, (16, 199), WARN)
        assert "\tkeyring\n" in (app_data / "profiles.tsv").read_text()
        gui.key("Escape", "Escape", "Escape", "Escape")
        assert app.wait(timeout=3) == 0
        app, _ = start()
        gui.key("Return")
        wait_for("OS keyring password did not connect", lambda: server_log.read_text().count("Accepted password") >= 6)
        interactive()
        gui.key("F10")
        gui.home()
        gui.passwords()
        gui.click(385, 247)
        gui.expect("Password forgotten.", BODY, (16, 199), WARN)
        gui.key("Escape", "Escape", "Escape", "Escape")
        assert app.wait(timeout=3) == 0

        app, _ = start(agent=True)
        gui.key("Return")
        wait_for("Agent public key was not accepted", lambda: "Accepted publickey" in server_log.read_text())
        interactive()
        gui.key("F10")
        gui.home()
        print("Real Secret Service store/lookup/clear and SSH agent authentication passed.")

        accepted_before = server_log.read_text().count("Accepted ")
        failed_before = server_log.read_text().count("Failed password")
        sshd.terminate()
        sshd.wait(timeout=4)
        gui.key("Return")
        gui.expect("Connection refused.", BODY, (10, 9), WARN)
        gui.key("F10")
        gui.home()
        server("host2")
        gui.key("Return")
        gui.expect("Host key changed.", BODY, (10, 9), WARN)
        assert host_bytes == (app_data / "known_hosts").read_bytes()
        assert accepted_before == server_log.read_text().count("Accepted ")
        assert failed_before == server_log.read_text().count("Failed password")
        gui.key("F10")
        gui.home()
        gui.options()
        gui.key("Tab", "Tab", "Return")
        gui.title("Remove this host?")
        gui.key("Tab", "Return")
        gui.home()
        assert len((app_data / "profiles.tsv").read_text().splitlines()) == 1
        print("Refused connection, rotated host-key block, retry navigation and keyboard removal passed.")

        def proc_resource():
            stat = (Path("/proc") / str(app.pid) / "stat").read_text().rsplit(")", 1)[1].split()
            memory = (Path("/proc") / str(app.pid) / "status").read_text().splitlines()
            mem = {line.split()[0]: int(line.split()[1]) for line in memory
                   if line.startswith(("VmRSS:", "RssAnon:"))}
            return int(stat[11]) + int(stat[12]), mem

        time.sleep(0.3)
        t0, _ = proc_resource()
        frame_count0 = frames.tell()
        time.sleep(2)
        t1, mem = proc_resource()
        count = frames.tell() - frame_count0
        if args.frame_counter:
            assert frame_count0 and count == 0, f"idle presented {count} frames"
            print("SDL_RenderPresent count over 2s settled home-screen idle: 0.")
        print(f"Entry appeared in {start_time * 1000:.0f} ms (40 ms sampling); "
              f"idle CPU ticks over 2s: {t1 - t0}; "
              f"process VmRSS: {mem['VmRSS:']} KiB, RssAnon: {mem['RssAnon:']} KiB.")
        gui.key("Escape")
        assert app.wait(timeout=3) == 0
        disk = [p for p in app_data.iterdir() if p.is_file()] + list(runtime.glob("*.log"))
        disk += list(home.glob(".bash_history"))
        assert all(s.encode() not in p.read_bytes() for p in disk
                   for s in (password, passphrase, keyring_passphrase))
        print("Generated secrets absent from profile/trust/metadata files and captured logs.")


if __name__ == "__main__":
    main()
