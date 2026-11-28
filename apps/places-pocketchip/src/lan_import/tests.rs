use super::*;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

struct TempDirectory(PathBuf);

impl TempDirectory {
    fn new(label: &str) -> TestResult<Self> {
        let id = token()?;
        let dir = std::env::temp_dir().join(format!("{label}-{id}"));
        fs::create_dir(&dir)?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn new_session(levels: &Path, time: Duration) -> TestResult<ImportSession> {
    let editor = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/level-editor/index.html");
    Ok(ImportSession::bind(
        LanAddress {
            ip: Ipv4Addr::LOCALHOST,
            mask: Ipv4Addr::new(255, 0, 0, 0),
        },
        levels.to_owned(),
        HashSet::from(["places_demo".to_owned()]),
        Some(editor),
        time,
    )?)
}

fn exchange(
    session: &ImportSession,
    method: &str,
    suffix: &str,
    extra: &str,
    data: &[u8],
) -> TestResult<String> {
    let url = session.url().trim_start_matches("http://");
    let (host, path) = url.split_once('/').ok_or("incomplete test URL")?;
    let mut stream = TcpStream::connect(host)?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    write!(
        stream,
        "{method} /{path}{suffix} HTTP/1.1\r\nHost: {host}\r\n{extra}\r\n"
    )?;
    stream.write_all(data)?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    Ok(response)
}

fn post(session: &ImportSession, name: &str, data: &[u8]) -> TestResult<String> {
    let header = format!(
        "Content-Type: application/json\r\nContent-Length: {}\r\nX-Level-Filename: {name}\r\n",
        data.len()
    );
    exchange(session, "POST", "upload", &header, data)
}

fn assert_closed(url: &str) -> TestResult {
    let (host, _) = url
        .trim_start_matches("http://")
        .split_once('/')
        .ok_or("incomplete test URL")?;
    assert!(TcpStream::connect(host).is_err());
    Ok(())
}

#[test]
fn uploaded_editor_export_becomes_discoverable_once_and_closes_listener() -> TestResult {
    let sandbox = TempDirectory::new("places-lan-roundtrip")?;
    let levels = sandbox.path().join("levels");
    let assets = sandbox.path().join("assets");
    let inbox = sandbox.path().join("import");
    fs::create_dir(&levels)?;
    let session = new_session(&levels, Duration::from_secs(10))?;
    let page = exchange(&session, "GET", "", "", b"")?;
    assert!(page.starts_with("HTTP/1.1 200") && page.contains("type=\"file\""));
    assert!(exchange(&session, "GET", "editor", "", b"")?.contains("Places Level Editor"));
    assert!(exchange(&session, "GET", "wrong", "", b"")?.starts_with("HTTP/1.1 404"));
    assert!(
        exchange(
            &session,
            "GET",
            "",
            "Origin: http://untrusted.invalid\r\n",
            b""
        )?
        .starts_with("HTTP/1.1 404")
    );
    assert!(post(&session, "../evil.json", b"not-json")?.starts_with("HTTP/1.1 422"));
    assert!(post(&session, "bad.json", b"not-json")?.starts_with("HTTP/1.1 422"));

    let export = include_bytes!("../../tests/fixtures/browser/portable_editor_export.json");
    assert!(post(&session, "browser_roundtrip.json", export)?.starts_with("HTTP/1.1 201"));
    let mut event = None;
    for _ in 0..40 {
        if let Some(ImportEvent::Imported(name)) = session.poll() {
            event = Some(name);
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(event.as_deref(), Some("Browser Round Trip"));
    assert_closed(session.url())?;
    let mut manager = crate::loader::LevelManager::with_paths(assets, levels, inbox);
    manager.refresh();
    assert!(
        manager
            .entries()
            .iter()
            .any(|entry| entry.id == "browser_roundtrip" && manager.load_level(entry).is_ok())
    );
    Ok(())
}

#[test]
fn cancellation_timeout_and_non_overwrite_are_enforced() -> TestResult {
    let sandbox = TempDirectory::new("places-lan-limits")?;
    let levels = sandbox.path().to_owned();
    let target = levels.join("home_wrong_scale.json");
    fs::write(&target, b"keep the original")?;
    let session = new_session(&levels, Duration::from_secs(5))?;
    let url = session.url().to_owned();
    let export = include_bytes!("../../assets/levels/home_wrong_scale.json");
    assert!(post(&session, "home_wrong_scale.json", export)?.contains("already exists"));
    assert_eq!(fs::read(target)?, b"keep the original");
    assert!(exchange(&session, "POST", "upload",
        "Content-Type: application/json\r\nContent-Length: 1048577\r\nX-Level-Filename: big.json\r\n", b"")?
        .starts_with("HTTP/1.1 413"));
    drop(session);
    assert_closed(&url)?;

    let session = new_session(&levels, Duration::from_millis(30))?;
    thread::sleep(Duration::from_millis(100));
    assert!(matches!(session.poll(), Some(ImportEvent::Closed(_))));
    assert_closed(session.url())
}
