use crate::{
    secret::valid_secret,
    store::{hex, random, Profile, State},
};
use std::{
    collections::VecDeque,
    env,
    fs::{self, DirBuilder, File},
    io::{self, Read, Write},
    net::Shutdown,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{
            fs::DirBuilderExt,
            net::{UnixListener, UnixStream},
            process::CommandExt,
        },
    },
    path::PathBuf,
    process::{Child, Command, ExitStatus, Stdio},
    time::Duration,
};
use zeroize::Zeroizing;

pub const ROWS: u16 = 14;
pub const COLS: u16 = 58;
const BUF_LIMIT: usize = 16384;
const PROMPT_LIMIT: usize = 4096;
const SOCKET: &str = "VITRALLIS_SSH_ASKPASS_SOCKET";

#[derive(Debug, Eq, PartialEq)]
pub enum Prompt {
    Trust {
        algorithm: String,
        fingerprint: String,
    },
    Password,
    Key,
    Other,
}

impl Prompt {
    fn classify(text: &str, expected: &str) -> Self {
        if text == expected {
            return Self::Password;
        }
        if text.starts_with("The authenticity of host '") {
            for line in text.lines() {
                if let Some((algorithm, fingerprint)) =
                    line.split_once(" key fingerprint is SHA256:")
                {
                    let fingerprint = fingerprint.trim_end_matches('.');
                    if algorithm.len() <= 24
                        && !algorithm.is_empty()
                        && algorithm
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                        && fingerprint.len() == 43
                        && fingerprint
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"+/".contains(&b))
                    {
                        return Self::Trust {
                            algorithm: algorithm.into(),
                            fingerprint: format!("SHA256:{fingerprint}"),
                        };
                    }
                }
            }
        }
        if text.starts_with("Enter passphrase for key '") {
            return Self::Key;
        }
        Self::Other
    }
}

pub struct Request {
    pub prompt: Prompt,
    socket: UnixStream,
}

impl Request {
    pub fn answer(mut self, reply: &[u8]) -> io::Result<()> {
        self.socket.write_all(reply)
    }
}

// Same executable doubles as OpenSSH's askpass helper. Only prompt text is in
// argv. The answer crosses a private local socket, then SSH's anonymous pipe.
pub fn askpass() -> io::Result<()> {
    let path = env::var_os(SOCKET).ok_or_else(|| io::Error::other("Missing prompt socket"))?;
    let text = env::args_os()
        .nth(1)
        .ok_or_else(|| io::Error::other("Missing prompt"))?;
    if text.as_encoded_bytes().len() > PROMPT_LIMIT
        || env::var_os("SSH_ASKPASS_PROMPT").is_some_and(|p| p == "none")
    {
        return Err(io::Error::other("Unsupported prompt"));
    }
    let mut socket = UnixStream::connect(path)?;
    socket.set_write_timeout(Some(Duration::from_secs(1)))?;
    socket.write_all(text.as_encoded_bytes())?;
    socket.shutdown(Shutdown::Write)?;
    let mut answer = Zeroizing::new(Vec::with_capacity(crate::secret::MAX_SECRET + 1));
    socket
        .take(u64::try_from(crate::secret::MAX_SECRET + 1).unwrap_or(513))
        .read_to_end(&mut answer)?;
    if !std::str::from_utf8(&answer).is_ok_and(valid_secret) {
        return Err(io::Error::other("Prompt canceled"));
    }
    io::stdout().lock().write_all(&answer)
}

pub fn is_askpass() -> bool {
    env::var_os(SOCKET).is_some()
}

struct PromptSocket {
    listener: UnixListener,
    dir: PathBuf,
}

impl PromptSocket {
    fn new() -> io::Result<Self> {
        let dir = PathBuf::from(format!("/tmp/vssh-{}", hex(&random::<16>()?)));
        DirBuilder::new().mode(0o700).create(&dir)?;
        let listener = UnixListener::bind(dir.join("a")).and_then(|sock| {
            sock.set_nonblocking(true)?;
            Ok(sock)
        });
        match listener {
            Ok(listener) => Ok(Self { listener, dir }),
            Err(e) => {
                let _ = fs::remove_file(dir.join("a"));
                let _ = fs::remove_dir(dir);
                Err(e)
            }
        }
    }
}

impl Drop for PromptSocket {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.dir.join("a"));
        let _ = fs::remove_dir(&self.dir);
    }
}

#[derive(Default)]
struct VtReply(VecDeque<u8>);

impl vt100::Callbacks for VtReply {
    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        i: Option<u8>,
        j: Option<u8>,
        params: &[&[u16]],
        c: char,
    ) {
        if self.0.len() > 256 {
            return;
        }
        match (i, j, params, c) {
            (None, None, [[0] | [], ..], 'c') => self.0.extend(b"\x1b[?1;2c"),
            (None, None, [[5], ..], 'n') => self.0.extend(b"\x1b[0n"),
            (None, None, [[6], ..], 'n') => {
                let (row, col) = screen.cursor_position();
                self.0
                    .extend(format!("\x1b[{};{}R", row + 1, col + 1).as_bytes());
            }
            _ => {}
        }
    }
}

// OSC/DCS/etc. have no role in a small connection terminal. Strip them
// before the VTE library to bound even unterminated string data from a server
// and never import clipboard, notification, or window-title instructions.
#[derive(Clone, Copy)]
enum ControlFilter {
    Ground,
    Escape,
    String,
    StringEscape,
}

impl ControlFilter {
    fn feed(&mut self, parser: &mut vt100::Parser<VtReply>, bytes: &[u8]) {
        let mut filtered = [0; 4097];
        let mut used = 0;
        for &byte in bytes {
            match (*self, byte) {
                (Self::Ground | Self::Escape, 0x1b) => *self = Self::Escape,
                (Self::Escape, b']' | b'P' | b'_' | b'^' | b'X') => *self = Self::String,
                (Self::Escape, _) => {
                    filtered[used] = 0x1b;
                    filtered[used + 1] = byte;
                    used += 2;
                    *self = Self::Ground;
                }
                (Self::Ground, _) => {
                    filtered[used] = byte;
                    used += 1;
                }
                (Self::String | Self::StringEscape, 7 | 0x18 | 0x1a)
                | (Self::StringEscape, b'\\') => *self = Self::Ground,
                (Self::String | Self::StringEscape, 0x1b) => *self = Self::StringEscape,
                (Self::String | Self::StringEscape, _) => *self = Self::String,
            }
        }
        parser.process(&filtered[..used]);
    }
}

pub struct Session {
    child: Child,
    master: File,
    prompts: PromptSocket,
    expected: String,
    input: VecDeque<u8>,
    pub cached_attempted: bool,
    pub password_requests: usize,
    pub ready: bool,
    pub request: Option<Request>,
    parser: vt100::Parser<VtReply>,
    filter: ControlFilter,
    pub status: Option<ExitStatus>,
}

// libc exposes ioctl request numbers as different integer types on the two
// supported development/target platforms.
#[cfg(target_os = "macos")]
fn tty_ioctl() -> libc::c_ulong {
    libc::TIOCSCTTY.into()
}

#[cfg(target_os = "linux")]
const fn tty_ioctl() -> libc::c_ulong {
    libc::TIOCSCTTY
}

fn pty() -> io::Result<(File, File)> {
    let mut master = -1;
    let mut slave = -1;
    let mut size = libc::winsize {
        ws_row: ROWS,
        ws_col: COLS,
        ws_xpixel: 464,
        ws_ypixel: 224,
    };
    // openpty initializes both descriptors or fails. Wrap them immediately so
    // subsequent failures close both; the child only inherits stdio.
    if unsafe {
        libc::openpty(
            &raw mut master,
            &raw mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut size,
        )
    } == -1
    {
        return Err(io::Error::last_os_error());
    }
    let (master, slave) = unsafe { (File::from_raw_fd(master), File::from_raw_fd(slave)) };
    let mut settings = termios(&slave)?;
    settings.c_lflag |= libc::ICANON | libc::ECHO;
    if unsafe { libc::tcsetattr(slave.as_raw_fd(), libc::TCSANOW, &raw const settings) } == -1 {
        return Err(io::Error::last_os_error());
    }
    for file in [&master, &slave] {
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) } == -1 {
            return Err(io::Error::last_os_error());
        }
    }
    let flags = unsafe { libc::fcntl(master.as_raw_fd(), libc::F_GETFL) };
    if flags == -1
        || unsafe { libc::fcntl(master.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK) } == -1
    {
        return Err(io::Error::last_os_error());
    }
    Ok((master, slave))
}

fn termios(file: &File) -> io::Result<libc::termios> {
    let mut out = std::mem::MaybeUninit::<libc::termios>::uninit();
    if unsafe { libc::tcgetattr(file.as_raw_fd(), out.as_mut_ptr()) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { out.assume_init() })
}

impl Session {
    pub fn start(state: &State, host: &Profile) -> io::Result<Self> {
        state.check_known_hosts()?;
        let (master, slave) = pty()?;
        let prompts = PromptSocket::new()?;
        let alias = format!("[{}]:{}", host.host, host.port);
        let mut command = Command::new("/usr/bin/ssh");
        command.env_clear();
        for var in ["HOME", "SSH_AUTH_SOCK"] {
            if let Some(value) = env::var_os(var) {
                command.env(var, value);
            }
        }
        command
            .env("PATH", "/usr/bin:/bin")
            .env("TERM", "xterm")
            .env("LC_ALL", "C")
            .env("SSH_ASKPASS", env::current_exe()?)
            .env("SSH_ASKPASS_REQUIRE", "force")
            .env(SOCKET, prompts.dir.join("a"))
            .current_dir(&state.root)
            .args([
                "-F",
                "/dev/null",
                "-tt",
                "-e",
                "none",
                "-o",
                "StrictHostKeyChecking=ask",
                "-o",
                "UserKnownHostsFile=./known_hosts",
                "-o",
                "GlobalKnownHostsFile=/dev/null",
                "-o",
                "HashKnownHosts=yes",
                "-o",
                "CheckHostIP=no",
                "-o",
                "NoHostAuthenticationForLocalhost=no",
                "-o",
                "UpdateHostKeys=no",
                "-o",
                "FingerprintHash=sha256",
                "-o",
                "ClearAllForwardings=yes",
                "-o",
                "PreferredAuthentications=publickey,password",
                "-o",
                "KbdInteractiveAuthentication=no",
                "-o",
                "NumberOfPasswordPrompts=3",
                "-o",
                "ConnectTimeout=8",
                "-o",
                "ServerAliveInterval=15",
                "-o",
                "ServerAliveCountMax=2",
                "-o",
                &format!("HostKeyAlias={alias}"),
                "-p",
                &host.port.to_string(),
                "-l",
                &host.user,
                "--",
                &host.host,
            ])
            .stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave));
        #[cfg(target_os = "linux")]
        let parent = unsafe { libc::getpid() };
        // Only async-signal-safe syscalls after fork. fd 0 is already the slave.
        unsafe {
            command.pre_exec(move || {
                #[cfg(target_os = "linux")]
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) == -1
                    || libc::getppid() != parent
                {
                    return Err(io::Error::from_raw_os_error(libc::ECHILD));
                }
                if libc::setsid() == -1 || libc::ioctl(0, tty_ioctl(), 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn()?;
        let mut parser = vt100::Parser::new_with_callbacks(ROWS, COLS, 160, VtReply::default());
        parser.process(b"Connecting...\r\n");
        Ok(Self {
            child,
            master,
            prompts,
            expected: format!("{}@{alias}'s password: ", host.user),
            input: VecDeque::new(),
            cached_attempted: false,
            password_requests: 0,
            ready: false,
            request: None,
            parser,
            filter: ControlFilter::Ground,
            status: None,
        })
    }

    pub fn screen(&self) -> &vt100::Screen {
        self.parser.screen()
    }

    pub fn scroll(&mut self, unit: i32) {
        let next = self
            .screen()
            .scrollback()
            .saturating_add_signed(unit as isize);
        self.parser.screen_mut().set_scrollback(next);
    }

    pub fn queue(&mut self, bytes: &[u8]) {
        if !self.ready || self.status.is_some() {
            return;
        }
        if self.input.len() + bytes.len() <= BUF_LIMIT {
            self.input.extend(bytes);
        }
        self.parser.screen_mut().set_scrollback(0);
    }

    pub fn poll(&mut self) -> io::Result<bool> {
        let mut changed = false;
        if self.status.is_none() {
            if let Some(status) = self.child.try_wait()? {
                self.status = Some(status);
                self.request = None;
                changed = true;
            }
        }
        let mut data = [0; 4096];
        for _ in 0..4 {
            match self.master.read(&mut data) {
                Ok(0) => break,
                Ok(n) => {
                    self.filter.feed(&mut self.parser, &data[..n]);
                    changed = true;
                }
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.raw_os_error() == Some(libc::EIO) =>
                {
                    break
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        if self.status.is_some() {
            return Ok(changed);
        }
        // OpenSSH puts the local PTY into raw mode only when entering its
        // interactive loop. Forced AskPass never needs the PTY before then.
        // This keeps keystrokes typed during auth out of the shell, without
        // trusting a remote banner or scanning its text for a fake prompt.
        if !self.ready
            && termios(&self.master).is_ok_and(|t| t.c_lflag & (libc::ICANON | libc::ECHO) == 0)
        {
            self.ready = true;
            changed = true;
        }
        let replies = &mut self.parser.callbacks_mut().0;
        if self.ready && self.input.len() + replies.len() <= BUF_LIMIT {
            self.input.append(replies);
        } else {
            replies.clear();
        }
        if !self.input.is_empty() {
            let chunk = self.input.as_slices().0;
            match self.master.write(chunk) {
                Ok(n) => {
                    self.input.drain(..n);
                }
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        if self.request.is_none() {
            match self.prompts.listener.accept() {
                Ok((mut socket, _)) => {
                    socket.set_read_timeout(Some(Duration::from_millis(50)))?;
                    socket.set_write_timeout(Some(Duration::from_millis(50)))?;
                    let mut text = String::new();
                    if (&mut socket)
                        .take((PROMPT_LIMIT + 1) as u64)
                        .read_to_string(&mut text)
                        .is_ok()
                        && text.len() <= PROMPT_LIMIT
                    {
                        let prompt = Prompt::classify(&text, &self.expected);
                        if prompt == Prompt::Password {
                            self.password_requests += 1;
                        }
                        self.request = Some(Request { prompt, socket });
                        changed = true;
                    }
                }
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(changed)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.request = None;
        if self.status.is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ControlFilter, Prompt, VtReply};

    #[test]
    fn accepts_only_known_open_ssh_prompts() {
        let pass = "name@[localhost]:22's password: ";
        assert_eq!(Prompt::classify(pass, pass), Prompt::Password);
        assert_eq!(Prompt::classify("password:", pass), Prompt::Other);
        assert_eq!(
            Prompt::classify("Enter passphrase for key '/a': ", pass),
            Prompt::Key
        );
        let fingerprint = format!("SHA256:{}", "a".repeat(43));
        let prompt = format!("The authenticity of host 'localhost' can't be established.\nED25519 key fingerprint is {fingerprint}.");
        assert_eq!(
            Prompt::classify(&prompt, pass),
            Prompt::Trust {
                algorithm: "ED25519".into(),
                fingerprint
            }
        );
        assert_eq!(
            Prompt::classify(
                "The authenticity of host 'a'\nED25519 key fingerprint is SHA256:nope.",
                pass
            ),
            Prompt::Other
        );
        assert_eq!(
            Prompt::classify("WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!", pass),
            Prompt::Other
        );
    }

    #[test]
    fn filters_remote_payloads_across_reads_and_preserves_csi() {
        let mut parser = vt100::Parser::new_with_callbacks(2, 12, 4, VtReply::default());
        let mut filter = ControlFilter::Ground;
        filter.feed(&mut parser, b"abc\x1b");
        filter.feed(&mut parser, b"]52;c;");
        filter.feed(&mut parser, &[b'A'; 4096]);
        filter.feed(&mut parser, b"\x1b");
        filter.feed(&mut parser, b"\\\x1b[31mred\x1b[0m");
        assert_eq!(parser.screen().contents(), "abcred");
        assert_eq!(
            parser.screen().cell(0, 3).unwrap().fgcolor(),
            vt100::Color::Idx(1)
        );
    }
}
