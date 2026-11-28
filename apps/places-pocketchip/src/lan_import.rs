//! One-file, explicit LAN pairing. No listener exists outside an import session.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const SESSION_TIME: Duration = Duration::from_secs(180);
const REQUEST_TIME: Duration = Duration::from_secs(12);
const IO_TICK: Duration = Duration::from_millis(150);
const MAX_HEADER: usize = 8192;
const MAX_UPLOAD: usize = 1024 * 1024;
const MAX_EDITOR: u64 = 2 * 1024 * 1024;
const UPLOAD_PAGE: &str = include_str!("../tools/level-editor/upload.html");

#[derive(Debug)]
pub enum ImportEvent {
    Receiving,
    Imported(String),
    Rejected(String),
    Closed(String),
}

#[derive(Clone, Copy)]
struct LanAddress {
    ip: Ipv4Addr,
    mask: Ipv4Addr,
}

impl LanAddress {
    fn allows_peer(self, peer: IpAddr) -> bool {
        let IpAddr::V4(peer) = peer else {
            return false;
        };
        let mask = u32::from(self.mask);
        (peer.is_private() || peer.is_link_local() || (self.ip.is_loopback() && peer.is_loopback()))
            && (u32::from(peer) & mask) == (u32::from(self.ip) & mask)
    }

    fn select() -> Result<Self, String> {
        let requested = std::env::var("PLACES_IMPORT_BIND").ok();
        let mut addresses: Vec<_> = if_addrs::get_if_addrs()
            .map_err(|error| format!("Could not find the local network: {error}"))?
            .into_iter()
            .filter_map(|iface| match iface.addr {
                if_addrs::IfAddr::V4(v4)
                    if (v4.ip.is_private() || v4.ip.is_link_local())
                        && !v4.netmask.is_unspecified() =>
                {
                    Some((
                        iface.name,
                        Self {
                            ip: v4.ip,
                            mask: v4.netmask,
                        },
                    ))
                }
                if_addrs::IfAddr::V4(_) | if_addrs::IfAddr::V6(_) => None,
            })
            .collect();
        // Prefer a Wi-Fi interface over wired or link-local interfaces. An
        // operator can pick a different assigned private IPv4 address explicitly.
        addresses.sort_by_cached_key(|(name, addr)| {
            (
                addr.ip.is_link_local(),
                !name.starts_with("wl"),
                name.clone(),
                addr.ip,
            )
        });
        addresses
            .into_iter()
            .map(|(_, addr)| addr)
            .find(|addr| {
                requested
                    .as_ref()
                    .is_none_or(|ip| ip.parse() == Ok(addr.ip))
            })
            .ok_or_else(|| {
                "No usable private IPv4 address. Join Wi-Fi or import from AppData/import.".into()
            })
    }
}

pub struct ImportSession {
    address: String,
    events: Arc<Mutex<Option<ImportEvent>>>,
    cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl ImportSession {
    pub fn start(
        levels: PathBuf,
        occupied: HashSet<String>,
        editor: Option<PathBuf>,
    ) -> Result<Self, String> {
        Self::bind(
            LanAddress::select()?,
            levels,
            occupied,
            editor,
            SESSION_TIME,
        )
    }

    fn bind(
        lan: LanAddress,
        levels: PathBuf,
        occupied: HashSet<String>,
        editor: Option<PathBuf>,
        lifetime: Duration,
    ) -> Result<Self, String> {
        if !fs::symlink_metadata(&levels).is_ok_and(|meta| meta.is_dir()) {
            return Err("The private AppData/levels directory is unavailable".into());
        }
        let listener = TcpListener::bind(SocketAddrV4::new(lan.ip, 0))
            .map_err(|error| format!("Could not start LAN import: {error}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|error| error.to_string())?;
        let host = listener
            .local_addr()
            .map_err(|error| error.to_string())?
            .to_string();
        let pairing = format!("/{}/", token()?);
        let address = format!("http://{host}{pairing}");
        let cancel = Arc::new(AtomicBool::new(false));
        let events = Arc::new(Mutex::new(None));
        let state = Server {
            lan,
            host,
            pairing,
            levels,
            occupied,
            editor,
            events: Arc::clone(&events),
            cancel: Arc::clone(&cancel),
            expires: deadline_after(lifetime),
        };
        let worker = thread::Builder::new()
            .name("places-lan-import".into())
            .spawn(move || state.run(listener))
            .map_err(|error| format!("Could not start import worker: {error}"))?;
        Ok(Self {
            address,
            events,
            cancel,
            worker: Some(worker),
        })
    }

    pub fn url(&self) -> &str {
        &self.address
    }

    pub fn poll(&self) -> Option<ImportEvent> {
        self.events.lock().ok()?.take()
    }
}

impl Drop for ImportSession {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn deadline_after(duration: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(duration).unwrap_or(now)
}

fn token() -> Result<String, String> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes)
        .map_err(|error| format!("Could not generate a pairing URL: {error}"))?;
    Ok(bytes
        .iter()
        .flat_map(|&b| {
            [
                char::from(HEX.get(usize::from(b >> 4)).copied().unwrap_or(b'0')),
                char::from(HEX.get(usize::from(b & 15)).copied().unwrap_or(b'0')),
            ]
        })
        .collect())
}

struct Server {
    lan: LanAddress,
    host: String,
    pairing: String,
    levels: PathBuf,
    occupied: HashSet<String>,
    editor: Option<PathBuf>,
    events: Arc<Mutex<Option<ImportEvent>>>,
    cancel: Arc<AtomicBool>,
    expires: Instant,
}

impl Server {
    fn run(self, listener: TcpListener) {
        let event = loop {
            if self.cancel.load(Ordering::Relaxed) {
                break None;
            }
            if Instant::now() >= self.expires {
                break Some(ImportEvent::Closed(
                    "Pairing expired. Reopen Import Level to try again.".into(),
                ));
            }
            match listener.accept() {
                Ok((mut stream, peer)) if self.lan.allows_peer(peer.ip()) => {
                    if let Some(name) = self.handle(&mut stream) {
                        break Some(ImportEvent::Imported(name));
                    }
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(25));
                }
                Err(error) => {
                    break Some(ImportEvent::Closed(format!("LAN import stopped: {error}")));
                }
            }
        };
        drop(listener);
        if let Some(event) = event {
            self.publish_event(event);
        }
    }

    fn publish_event(&self, event: ImportEvent) {
        if let Ok(mut slot) = self.events.lock() {
            *slot = Some(event);
        }
    }

    fn active(&self, deadline: Instant) -> bool {
        !self.cancel.load(Ordering::Relaxed) && Instant::now() < deadline
    }

    fn handle(&self, stream: &mut TcpStream) -> Option<String> {
        stream.set_read_timeout(Some(IO_TICK)).ok()?;
        stream.set_write_timeout(Some(IO_TICK)).ok()?;
        let deadline = self.expires.min(deadline_after(REQUEST_TIME));
        let result = self.receive(stream, deadline);
        match result {
            Ok(RouteResult::Pairing) => {
                let _ = respond(
                    stream,
                    "200 OK",
                    "text/html; charset=utf-8",
                    UPLOAD_PAGE.as_bytes(),
                );
                None
            }
            Ok(RouteResult::Editor) => {
                let editor = self.editor.as_deref().and_then(read_editor);
                let _ = match editor {
                    Some(data) => respond(stream, "200 OK", "text/html; charset=utf-8", &data),
                    None => respond(
                        stream,
                        "404 Not Found",
                        "text/plain; charset=utf-8",
                        b"Editor not found. Open the bundled HTML on a computer.",
                    ),
                };
                None
            }
            Ok(RouteResult::Stored(name)) => {
                let message =
                    format!("Imported {name}. Back on PocketCHIP, open Level Select to play.");
                let _ = respond(
                    stream,
                    "201 Created",
                    "text/plain; charset=utf-8",
                    message.as_bytes(),
                );
                Some(name)
            }
            Err(failure) => {
                let _ = respond(
                    stream,
                    failure.status,
                    "text/plain; charset=utf-8",
                    failure.message.as_bytes(),
                );
                if failure.report {
                    self.publish_event(ImportEvent::Rejected(failure.message));
                }
                None
            }
        }
    }

    fn receive(&self, stream: &mut TcpStream, deadline: Instant) -> Result<RouteResult, Failure> {
        let mut data = Vec::with_capacity(MAX_HEADER);
        let mut block = [0u8; 4096];
        let header_end = loop {
            self.read_chunk(stream, deadline, &mut block, &mut data)?;
            if let Some(end) = data.windows(4).position(|mark| mark == b"\r\n\r\n")
                && end <= MAX_HEADER
            {
                break end;
            }
            if data.len() >= MAX_HEADER {
                return Err(Failure::bad("Request headers are too large"));
            }
        };
        let header = std::str::from_utf8(data.get(..header_end).ok_or_else(Failure::not_found)?)
            .map_err(|_| Failure::bad("Request headers are invalid"))?;
        let headers = Headers::parse(header, &self.host)?;
        if headers.method == "GET" {
            if headers.path == self.pairing {
                return Ok(RouteResult::Pairing);
            }
            if headers.path == format!("{}editor", self.pairing) {
                return Ok(RouteResult::Editor);
            }
        }
        if headers.method != "POST" || headers.path != format!("{}upload", self.pairing) {
            return Err(Failure::not_found());
        }
        let size = headers.upload_size()?;
        if !headers.filename.is_some_and(safe_filename) {
            return Err(Failure::rejected(
                "Use a .json level filename with letters, digits, hyphens or underscores.",
            ));
        }
        self.publish_event(ImportEvent::Receiving);
        let body_at = header_end.saturating_add(4);
        let body_end = body_at.saturating_add(size);
        while data.len() < body_end {
            self.read_chunk(stream, deadline, &mut block, &mut data)
                .map_err(|error| Failure::rejected(error.message))?;
        }
        let body = data
            .get(body_at..body_end)
            .ok_or_else(|| Failure::bad("Incomplete JSON upload"))?;
        let level: crate::level::LevelDef = serde_json::from_slice(body)
            .map_err(|error| Failure::rejected(format!("Invalid level JSON: {error}")))?;
        if level.name.chars().count() > 96 || level.name.chars().any(char::is_control) {
            return Err(Failure::rejected(
                "Use a level name with at most 96 printable characters.",
            ));
        }
        if !safe_stem(&level.id) || self.occupied.contains(&level.id) {
            return Err(Failure::rejected(
                "The level ID is invalid or already installed.",
            ));
        }
        crate::loader::validate_level(&level).map_err(Failure::rejected)?;
        let destination = self.levels.join(format!("{}.json", level.id));
        self.store(body, &destination, deadline)?;
        Ok(RouteResult::Stored(level.name))
    }

    fn read_chunk(
        &self,
        stream: &mut TcpStream,
        deadline: Instant,
        block: &mut [u8],
        out: &mut Vec<u8>,
    ) -> Result<(), Failure> {
        while self.active(deadline) {
            match stream.read(block) {
                Ok(0) => return Err(Failure::bad("Connection closed early")),
                Ok(n) => {
                    out.extend_from_slice(
                        block
                            .get(..n)
                            .ok_or_else(|| Failure::bad("Invalid read length"))?,
                    );
                    return Ok(());
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::Interrupted
                    ) => {}
                Err(_) => return Err(Failure::bad("Could not read the request")),
            }
        }
        Err(Failure::bad("Upload cancelled or timed out"))
    }

    fn store(&self, bytes: &[u8], destination: &Path, deadline: Instant) -> Result<(), Failure> {
        let temporary = self.levels.join(format!(
            ".upload-{}.tmp",
            token().map_err(Failure::rejected)?
        ));
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary).map_err(|error| {
            Failure::rejected(format!("Could not open private upload file: {error}"))
        })?;
        let result = (|| {
            file.write_all(bytes)?;
            file.sync_all()?;
            if !self.active(deadline) {
                return Err(io::Error::other("Import cancelled or expired"));
            }
            // Publish only a complete file and never replace an existing file or symlink.
            fs::hard_link(&temporary, destination)
        })();
        let _ = fs::remove_file(&temporary);
        result.map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                Failure::rejected("A level with that ID already exists. Change the ID in the editor and export again.")
            } else {
                Failure::rejected(format!("Could not save the private level: {error}"))
            }
        })
    }
}

fn read_editor(path: &Path) -> Option<Vec<u8>> {
    let file = fs::File::open(path).ok()?;
    if !file.metadata().is_ok_and(|metadata| metadata.is_file()) {
        return None;
    }
    let mut data = Vec::new();
    file.take(MAX_EDITOR + 1).read_to_end(&mut data).ok()?;
    (u64::try_from(data.len()).ok()? <= MAX_EDITOR).then_some(data)
}

enum RouteResult {
    Pairing,
    Editor,
    Stored(String),
}

struct Headers<'a> {
    method: &'a str,
    path: &'a str,
    length: Option<&'a str>,
    filename: Option<&'a str>,
    content_type: Option<&'a str>,
}

impl<'a> Headers<'a> {
    fn parse(text: &'a str, expected_host: &str) -> Result<Self, Failure> {
        let mut lines = text.split("\r\n");
        let mut request = lines
            .next()
            .ok_or_else(Failure::not_found)?
            .split_ascii_whitespace();
        let method = request.next().ok_or_else(Failure::not_found)?;
        let path = request.next().ok_or_else(Failure::not_found)?;
        if request.next() != Some("HTTP/1.1") || request.next().is_some() {
            return Err(Failure::bad("This page requires HTTP/1.1"));
        }
        let mut out = Self {
            method,
            path,
            length: None,
            filename: None,
            content_type: None,
        };
        let mut host = None;
        let mut origin = None;
        for line in lines {
            let (key, value) = line
                .split_once(':')
                .ok_or_else(|| Failure::bad("Malformed request header"))?;
            let value = value.trim();
            match key.to_ascii_lowercase().as_str() {
                "host" => unique(&mut host, value)?,
                "origin" => unique(&mut origin, value)?,
                "content-length" => unique(&mut out.length, value)?,
                "content-type" => unique(&mut out.content_type, value)?,
                "x-level-filename" => unique(&mut out.filename, value)?,
                "transfer-encoding" => {
                    return Err(Failure::bad("Streaming uploads are not supported"));
                }
                _ => {}
            }
        }
        if host != Some(expected_host)
            || origin.is_some_and(|site| site.strip_prefix("http://") != Some(expected_host))
        {
            return Err(Failure::not_found());
        }
        Ok(out)
    }

    fn upload_size(&self) -> Result<usize, Failure> {
        if self.content_type != Some("application/json") {
            return Err(Failure::rejected(
                "The upload must be an exported JSON level",
            ));
        }
        match self.length.and_then(|length| length.parse::<usize>().ok()) {
            Some(n) if (1..=MAX_UPLOAD).contains(&n) => Ok(n),
            _ => Err(Failure {
                status: "413 Content Too Large",
                message: "The level must be between 1 byte and 1 MiB.".into(),
                report: true,
            }),
        }
    }
}

fn unique<'a>(slot: &mut Option<&'a str>, value: &'a str) -> Result<(), Failure> {
    if slot.replace(value).is_some() {
        return Err(Failure::bad("Duplicate request header"));
    }
    Ok(())
}

fn safe_stem(stem: &str) -> bool {
    !stem.is_empty()
        && stem.len() <= 64
        && stem
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn safe_filename(name: &str) -> bool {
    name.strip_suffix(".json").is_some_and(safe_stem)
}

struct Failure {
    status: &'static str,
    message: String,
    report: bool,
}

impl Failure {
    fn bad(message: &str) -> Self {
        Self {
            status: "400 Bad Request",
            message: message.into(),
            report: false,
        }
    }
    fn not_found() -> Self {
        Self {
            status: "404 Not Found",
            message: "Pairing page not found".into(),
            report: false,
        }
    }
    fn rejected(message: impl Into<String>) -> Self {
        Self {
            status: "422 Unprocessable Content",
            message: message.into(),
            report: true,
        }
    }
}

fn respond(stream: &mut TcpStream, status: &str, media: &str, body: &[u8]) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {media}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; connect-src 'self'; form-action 'none'; base-uri 'none'\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)
}

#[cfg(test)]
mod tests;
