use std::{
    env,
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Read, Write},
    net::IpAddr,
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Component, Path, PathBuf},
};

pub const APP_ID: &str = "io.vitrallis.ssh";
pub const MAX_PROFILES: usize = 64;
const MAX_INDEX: usize = 48 * 1024;
const MAX_HOSTKEYS: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Backend {
    #[default]
    Prompt,
    Keyring,
    Vault,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Profile {
    pub id: String,
    pub label: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub backend: Backend,
}

pub fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut out = [0; N];
    getrandom::fill(&mut out).map_err(|_| io::Error::other("System randomness unavailable"))?;
    Ok(out)
}

pub fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(char::from(HEX[usize::from(byte >> 4)]));
        output.push(char::from(HEX[usize::from(byte & 15)]));
    }
    output
}

impl Profile {
    pub fn from_fields(
        id: String,
        fields: &[String; 4],
        backend: Backend,
    ) -> Result<Self, &'static str> {
        let label = fields[0].trim();
        if label.is_empty() || label.len() > 64 || !label.bytes().all(|b| (32..=126).contains(&b)) {
            return Err("Use 1-64 plain ASCII characters for the label.");
        }
        let host = fields[1].trim();
        let host = if let Ok(ip) = host.parse::<IpAddr>() {
            ip.to_string()
        } else {
            let suffix = host.strip_suffix('.').unwrap_or(host);
            if suffix.is_empty()
                || suffix.len() > 253
                || !suffix.split('.').all(|part| {
                    !part.is_empty()
                        && part.len() <= 63
                        && !part.starts_with('-')
                        && !part.ends_with('-')
                        && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
            {
                return Err("Use a DNS name or a bare IPv4/IPv6 address.");
            }
            host.to_ascii_lowercase()
        };
        let user = fields[2].trim();
        if user.is_empty()
            || user.len() > 64
            || !user.as_bytes()[0].is_ascii_alphanumeric() && !user.starts_with('_')
            || !user
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        {
            return Err("Username must use letters, digits, _, . or -.");
        }
        let port = match fields[3].trim() {
            "" => 22,
            s if s.bytes().all(|b| b.is_ascii_digit()) => s
                .parse::<u16>()
                .ok()
                .filter(|n| *n > 0)
                .ok_or("Use port 1-65535.")?,
            _ => return Err("Use port 1-65535."),
        };
        if id.len() != 32
            || !id
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Err("Invalid profile ID.");
        }
        Ok(Self {
            id,
            label: label.into(),
            host,
            port,
            user: user.into(),
            backend,
        })
    }

    pub fn fields(&self) -> [String; 4] {
        [
            self.label.clone(),
            self.host.clone(),
            self.user.clone(),
            self.port.to_string(),
        ]
    }

    pub fn credential_key(&self) -> String {
        format!("{}\t{}\t{}\t{}", self.id, self.host, self.port, self.user)
    }
}

pub struct State {
    pub root: PathBuf,
    _lock: File,
}

fn invalid_data() -> io::Error {
    io::Error::other("Unsafe or unreadable app data")
}

fn data_root() -> io::Result<PathBuf> {
    if env::var_os("VITRALLIS_APP_ID").is_some_and(|id| id != APP_ID) {
        return Err(invalid_data());
    }
    env::var_os("VITRALLIS_APP_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("HOME")
                .filter(|home| Path::new(home).is_absolute())
                .map(|home| {
                    PathBuf::from(home)
                        .join("Documents/Vitrallis/AppData")
                        .join(APP_ID)
                })
        })
        .ok_or_else(invalid_data)
}

fn ensure_private_dir(root: &Path) -> io::Result<()> {
    if !root.is_absolute() || root.file_name().is_none() {
        return Err(invalid_data());
    }
    let mut current = PathBuf::new();
    for part in root.components() {
        if !matches!(part, Component::RootDir | Component::Normal(_)) {
            return Err(invalid_data());
        }
        current.push(part);
        if let Err(error) = DirBuilder::new().mode(0o700).create(&current) {
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(error);
            }
        }
        if !fs::symlink_metadata(&current)?.is_dir() {
            return Err(invalid_data());
        }
    }
    let info = fs::symlink_metadata(root)?;
    if info.uid() != unsafe { libc::geteuid() } || info.mode() & 0o077 != 0 {
        return Err(invalid_data());
    }
    Ok(())
}

fn private_file(file: &File, limit: usize) -> io::Result<()> {
    let info = file.metadata()?;
    if !info.is_file()
        || info.uid() != unsafe { libc::geteuid() }
        || info.mode() & 0o077 != 0
        || info.nlink() != 1
        || info.len() > limit as u64
    {
        return Err(invalid_data());
    }
    Ok(())
}

impl State {
    pub fn open() -> io::Result<Self> {
        Self::at(data_root()?)
    }

    pub fn at(root: PathBuf) -> io::Result<Self> {
        ensure_private_dir(&root)?;
        let open = |name| {
            OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(root.join(name))
        };
        let lock = open("app.lock")?;
        private_file(&lock, 0)?;
        // The descriptor owns the lock until app exit. Do not unlink the lock file.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == -1 {
            return Err(io::Error::other("Vitrallis SSH is already open"));
        }
        private_file(&open("known_hosts")?, MAX_HOSTKEYS)?;
        Ok(Self { root, _lock: lock })
    }

    pub fn check_known_hosts(&self) -> io::Result<()> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.root.join("known_hosts"))?;
        private_file(&file, MAX_HOSTKEYS)
    }

    pub fn read(&self, name: &str, limit: usize) -> io::Result<Option<Vec<u8>>> {
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.root.join(name))
        {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        private_file(&file, limit)?;
        let mut data = Vec::new();
        file.take(limit as u64 + 1).read_to_end(&mut data)?;
        if data.len() > limit {
            return Err(invalid_data());
        }
        Ok(Some(data))
    }

    pub fn atomic_write(&self, name: &str, contents: &[u8]) -> io::Result<()> {
        let tmp = self.root.join(format!(".write-{}", hex(&random::<12>()?)));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| {
            file.write_all(contents)?;
            file.sync_all()?;
            fs::rename(&tmp, self.root.join(name))
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        } else {
            // Once rename commits, do not report a rollback if directory sync is unsupported.
            let _ = File::open(&self.root).and_then(|dir| dir.sync_all());
        }
        result
    }

    pub fn profiles(&self) -> io::Result<Vec<Profile>> {
        let Some(data) = self.read("profiles.tsv", MAX_INDEX)? else {
            return Ok(Vec::new());
        };
        let text = std::str::from_utf8(&data).map_err(|_| invalid_data())?;
        let mut lines = text.lines();
        if lines.next() != Some("vitrallis-ssh profiles 1") {
            return Err(invalid_data());
        }
        let mut saved: Vec<Profile> = Vec::new();
        for line in lines {
            let fields: Vec<_> = line.split('\t').collect();
            let [id, label, host, user, port, mode] = fields.as_slice() else {
                return Err(invalid_data());
            };
            let backend = match *mode {
                "prompt" => Backend::Prompt,
                "keyring" => Backend::Keyring,
                "vault" => Backend::Vault,
                _ => return Err(invalid_data()),
            };
            let values = [
                (*label).into(),
                (*host).into(),
                (*user).into(),
                (*port).into(),
            ];
            let p =
                Profile::from_fields((*id).into(), &values, backend).map_err(|_| invalid_data())?;
            if saved.len() >= MAX_PROFILES || saved.iter().any(|old| old.id == p.id) {
                return Err(invalid_data());
            }
            saved.push(p);
        }
        Ok(saved)
    }

    pub fn save_profiles(&self, profiles: &[Profile]) -> io::Result<()> {
        use std::fmt::Write as _;
        let mut index = String::from("vitrallis-ssh profiles 1\n");
        for p in profiles {
            let backend = match p.backend {
                Backend::Prompt => "prompt",
                Backend::Keyring => "keyring",
                Backend::Vault => "vault",
            };
            let _ = writeln!(
                index,
                "{}\t{}\t{}\t{}\t{}\t{}",
                p.id, p.label, p.host, p.user, p.port, backend
            );
        }
        self.atomic_write("profiles.tsv", index.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::{hex, random, Backend, Profile, State};
    use std::{fs, os::unix::fs::symlink, path::PathBuf};

    pub fn temp_root() -> PathBuf {
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        tmp.join(format!("vssh-test-{}", hex(&random::<12>().unwrap())))
    }

    #[test]
    fn validates_fields_without_shell_syntax() {
        let defaults = ["Lab", "HOME.Example", "work-user", ""].map(str::to_owned);
        let id = hex(&[17; 16]);
        let parse = |parts: &[String; 4]| Profile::from_fields(id.clone(), parts, Backend::Prompt);
        let profile = parse(&defaults).unwrap();
        assert_eq!(profile.host, "home.example");
        assert_eq!(profile.port, 22);
        for (index, values) in [
            (0, vec!["", "bad\tlabel", "bad\nlabel"]),
            (
                1,
                vec![
                    "-oProxyCommand",
                    "x;y",
                    "user@host",
                    "not a host",
                    "[::1]",
                    "a..b",
                    "ssh://a",
                ],
            ),
            (2, vec!["-ooption", "a@b", "john doe", "bad\nname", ""]),
            (3, vec!["0", "65536", "-2", "1.0", "2 2"]),
        ] {
            for value in values {
                let mut parts = defaults.clone();
                parts[index] = value.into();
                assert!(parse(&parts).is_err());
            }
        }
        let mut ipv6 = defaults;
        ipv6[1] = "0:0:0:0:0:0:0:1".into();
        ipv6[3] = "65535".into();
        assert_eq!(parse(&ipv6).unwrap().host, "::1");
        assert_eq!(parse(&ipv6).unwrap().port, 65535);
    }

    #[test]
    fn safe_storage_is_locked_and_rejects_links_and_malformed_index() {
        let root = temp_root();
        let state = State::at(root.clone()).unwrap();
        assert!(State::at(root.clone()).is_err());
        assert_eq!(state.profiles().unwrap(), [] as [Profile; 0]);
        state
            .atomic_write("profiles.tsv", b"not a profile index")
            .unwrap();
        assert!(state.profiles().is_err());
        fs::remove_file(root.join("known_hosts")).unwrap();
        symlink(root.join("profiles.tsv"), root.join("known_hosts")).unwrap();
        assert!(state.check_known_hosts().is_err());
        drop(state);
        fs::remove_dir_all(root).unwrap();
    }
}
