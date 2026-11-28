use crate::store::{random, Profile, State};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305,
};
use std::{
    fs,
    io::{Read, Write},
    process::{Command, Stdio},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

pub type Secret = Zeroizing<String>;
pub type VaultKey = Arc<Zeroizing<[u8; 32]>>;
pub type SecretResult<T> = Result<T, &'static str>;
const HEADER: &[u8; 8] = b"VSSH\x01\0\0\0";
const CHECK: &[u8] = b"Vitrallis SSH vault verifier";
const VAULT_ERR: &str = "Vault is unreadable or the passphrase is incorrect.";
const KEYRING_ERR: &str = "Credential service unavailable. Try the vault or prompt.";
pub const MAX_SECRET: usize = 512;

pub fn valid_secret(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_SECRET && !text.chars().any(char::is_control)
}

fn derive(pass: &str, salt: &[u8]) -> SecretResult<VaultKey> {
    // Version 1: Argon2id, 19 MiB, two passes, one lane.
    let params = Params::new(19 * 1024, 2, 1, Some(32)).map_err(|_| VAULT_ERR)?;
    let kdf = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0; 32]);
    kdf.hash_password_into(pass.as_bytes(), salt, &mut *key)
        .map_err(|_| VAULT_ERR)?;
    Ok(Arc::new(key))
}

fn seal(key: &VaultKey, data: &[u8], aad: &[u8]) -> SecretResult<Vec<u8>> {
    let nonce = random::<24>().map_err(|_| VAULT_ERR)?;
    let cipher = XChaCha20Poly1305::new((&***key).into());
    let ciphertext = cipher
        .encrypt((&nonce).into(), Payload { msg: data, aad })
        .map_err(|_| VAULT_ERR)?;
    let mut out = nonce.to_vec();
    out.extend(ciphertext);
    Ok(out)
}

fn unseal(key: &VaultKey, data: &[u8], aad: &[u8]) -> SecretResult<Zeroizing<Vec<u8>>> {
    let (nonce, cipher) = data.split_at_checked(24).ok_or(VAULT_ERR)?;
    XChaCha20Poly1305::new((&***key).into())
        .decrypt(nonce.into(), Payload { msg: cipher, aad })
        .map(Zeroizing::new)
        .map_err(|_| VAULT_ERR)
}

pub fn has_vault(state: &State) -> SecretResult<bool> {
    state
        .read("vault", 256)
        .map(|v| v.is_some())
        .map_err(|_| VAULT_ERR)
}

pub fn unlock(state: &State, pass: &str, create: bool) -> SecretResult<VaultKey> {
    if !valid_secret(pass) {
        return Err("Enter a vault passphrase.");
    }
    if let Some(data) = state.read("vault", 256).map_err(|_| VAULT_ERR)? {
        if create || !data.starts_with(HEADER) || data.len() != 24 + 24 + CHECK.len() + 16 {
            return Err(VAULT_ERR);
        }
        let key = derive(pass, &data[8..24])?;
        if unseal(&key, &data[24..], &data[..24])?.as_slice() != CHECK {
            return Err(VAULT_ERR);
        }
        return Ok(key);
    }
    if !create {
        return Err(VAULT_ERR);
    }
    if pass.chars().count() < 12 {
        return Err("Use a vault passphrase of at least 12 characters.");
    }
    let salt = random::<16>().map_err(|_| VAULT_ERR)?;
    let key = derive(pass, &salt)?;
    let mut header = HEADER.to_vec();
    header.extend(salt);
    header.extend(seal(&key, CHECK, &header)?);
    state
        .atomic_write("vault", &header)
        .map_err(|_| VAULT_ERR)?;
    Ok(key)
}

fn vault_name(p: &Profile) -> String {
    format!("vault-{}.sealed", p.id)
}

pub fn vault_write(state: &State, key: &VaultKey, p: &Profile, secret: &str) -> SecretResult<()> {
    let cipher = seal(key, secret.as_bytes(), p.credential_key().as_bytes())?;
    state
        .atomic_write(&vault_name(p), &cipher)
        .map_err(|_| VAULT_ERR)
}

pub fn vault_read(state: &State, key: &VaultKey, p: &Profile) -> SecretResult<Option<Secret>> {
    state
        .read(&vault_name(p), MAX_SECRET + 40)
        .map_err(|_| VAULT_ERR)?
        .map(|data| {
            let plain = unseal(key, &data, p.credential_key().as_bytes())?;
            let text = std::str::from_utf8(&plain).map_err(|_| VAULT_ERR)?;
            if !valid_secret(text) {
                return Err(VAULT_ERR);
            }
            Ok(Zeroizing::new(text.to_owned()))
        })
        .transpose()
}

pub fn vault_clear(state: &State, p: &Profile) -> SecretResult<()> {
    match fs::remove_file(state.root.join(vault_name(p))) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(VAULT_ERR),
    }
}

#[derive(Clone, Copy)]
pub enum Keyring<'a> {
    Lookup,
    Store(&'a str),
    Clear,
}

// Secret Service is optional on Linux. secret-tool uses a pipe, not argv/env,
// for the actual password, and output is never inherited by a terminal.
pub fn keyring(op: Keyring<'_>, p: &Profile) -> SecretResult<Option<Secret>> {
    let mut command = Command::new("/usr/bin/secret-tool");
    command.arg(match op {
        Keyring::Lookup => "lookup",
        Keyring::Store(_) => "store",
        Keyring::Clear => "clear",
    });
    if matches!(op, Keyring::Store(_)) {
        command.arg("--label=Vitrallis SSH");
    }
    let mut child = command
        .args([
            "application",
            "io.vitrallis.ssh",
            "profile",
            &p.credential_key(),
        ])
        .stdin(if matches!(op, Keyring::Store(_)) {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(if matches!(op, Keyring::Lookup) {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| KEYRING_ERR)?;

    let end = Instant::now() + Duration::from_secs(8);
    let result = (|| {
        if let Keyring::Store(secret) = op {
            child
                .stdin
                .take()
                .ok_or(KEYRING_ERR)?
                .write_all(secret.as_bytes())
                .map_err(|_| KEYRING_ERR)?;
        }
        loop {
            if let Some(status) = child.try_wait().map_err(|_| KEYRING_ERR)? {
                if !status.success() {
                    return Err(KEYRING_ERR);
                }
                if matches!(op, Keyring::Lookup) {
                    let mut contents = Zeroizing::new(Vec::with_capacity(MAX_SECRET + 1));
                    child
                        .stdout
                        .take()
                        .ok_or(KEYRING_ERR)?
                        .take((MAX_SECRET + 1) as u64)
                        .read_to_end(&mut contents)
                        .map_err(|_| KEYRING_ERR)?;
                    let text = std::str::from_utf8(&contents).map_err(|_| KEYRING_ERR)?;
                    if !valid_secret(text) {
                        return Err(KEYRING_ERR);
                    }
                    return Ok(Some(Zeroizing::new(text.to_owned())));
                }
                return Ok(None);
            }
            if Instant::now() >= end {
                return Err(KEYRING_ERR);
            }
            thread::sleep(Duration::from_millis(20));
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{unlock, valid_secret, vault_clear, vault_read, vault_write};
    use crate::store::{hex, random, Backend, Profile, State};

    #[test]
    fn rejects_control_characters_and_empty_or_oversized_values() {
        for invalid in ["", "\n", "\0", &"x".repeat(super::MAX_SECRET + 1)] {
            assert!(!valid_secret(invalid));
        }
        assert!(valid_secret("é"));
    }

    #[test]
    fn vault_is_authenticated_and_bound_to_the_endpoint() {
        let parent = std::env::temp_dir().canonicalize().unwrap();
        let root = parent.join(format!("vssh-test-{}", hex(&random::<12>().unwrap())));
        let state = State::at(root.clone()).unwrap();
        let passphrase = hex(&random::<24>().unwrap());
        let password = hex(&random::<16>().unwrap());
        let p = Profile::from_fields(
            hex(&[1; 16]),
            &["Lab", "localhost", "lab", "22"].map(str::to_owned),
            Backend::Vault,
        )
        .unwrap();
        let k = unlock(&state, &passphrase, true).unwrap();
        assert!(unlock(&state, &hex(&random::<16>().unwrap()), false).is_err());
        vault_write(&state, &k, &p, &password).unwrap();
        let file = root.join(super::vault_name(&p));
        let original = fs::read(&file).unwrap();
        assert!(!original
            .windows(password.len())
            .any(|s| s == password.as_bytes()));
        vault_write(&state, &k, &p, &password).unwrap();
        let mut sealed = fs::read(&file).unwrap();
        assert_ne!(original, sealed);
        let resumed = unlock(&state, &passphrase, false).unwrap();
        assert!(vault_read(&state, &resumed, &p)
            .unwrap()
            .is_some_and(|s| s.as_str() == password));
        let mut changed = p.clone();
        changed.port = 2222;
        assert!(vault_read(&state, &resumed, &changed).is_err());
        sealed[30] ^= 1;
        state.atomic_write(&super::vault_name(&p), &sealed).unwrap();
        assert!(vault_read(&state, &resumed, &p).is_err());
        vault_clear(&state, &p).unwrap();
        assert!(vault_read(&state, &resumed, &p).unwrap().is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
