//! Each cue-host's key: a secret only Cue holds, which a connection gives the host before the host lets it start,
//! write to, close or forget a session (host/src/server.rs). A host takes the first key it's given. Cue keeps each
//! host's key, by a name for that host, so it reaches its hosts again after it restarts (they keep running across
//! installs), out of the agents' reach: in your login keychain for the installed Cue; in a file of its own folder,
//! yours only, for a Cue with CUE_HOME set (tests, a test Cue), which never touches the keychain.

use std::path::PathBuf;

/// The keychain item's service; its account is the host's name.
#[cfg(target_os = "macos")]
const SERVICE: &str = "Cue host key";

/// A new key: 32 random bytes, in hex.
pub(super) fn new_key() -> String {
    let mut b = [0u8; 32];
    random(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(target_os = "macos")]
fn random(b: &mut [u8]) {
    // SAFETY: fills exactly the buffer given; it never fails.
    unsafe { libc::arc4random_buf(b.as_mut_ptr().cast(), b.len()) };
}

#[cfg(not(target_os = "macos"))]
fn random(b: &mut [u8]) {
    use std::io::Read;
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(b)).expect("random bytes from /dev/urandom");
}

/// Whether keys go to the keychain: the installed Cue only.
fn in_keychain() -> bool {
    cfg!(target_os = "macos") && !cfg!(test) && std::env::var_os("CUE_HOME").is_none()
}

/// The key kept for host `name`, if there is one.
pub(super) fn load(name: &str) -> Option<String> {
    #[cfg(target_os = "macos")]
    if in_keychain() {
        return match security_framework::passwords::get_generic_password(SERVICE, name) {
            Ok(b) => String::from_utf8(b).ok().filter(|k| !k.is_empty()),
            Err(e) => {
                // -25300: errSecItemNotFound, none kept yet.
                if e.code() != -25300 {
                    eprintln!("cue: couldn't read the key for cue-host at {name} from the keychain: {e}");
                }
                None
            }
        };
    }
    std::fs::read_to_string(file(name)).ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

/// `key` kept for host `name`, in place of any kept before.
pub(super) fn store(name: &str, key: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if in_keychain() {
        return security_framework::passwords::set_generic_password(SERVICE, name, key.as_bytes()).map_err(|e| e.to_string());
    }
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let f = file(name);
    let dir = f.parent().unwrap_or(&f).to_path_buf();
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).map_err(|e| e.to_string())?;
    // Written beside it, yours only from the start, then moved into place whole.
    let tmp = dir.join(format!(".{}.part-{}", f.file_name().unwrap_or_default().to_string_lossy(), std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut out = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp).map_err(|e| e.to_string())?;
    out.write_all(key.as_bytes()).map_err(|e| e.to_string())?;
    drop(out);
    std::fs::rename(&tmp, &f).map_err(|e| e.to_string())
}

/// Where a Cue with CUE_HOME set keeps host `name`'s key: `host-keys/<hash of name>` in its folder. Tests keep
/// theirs in their own home folder (CUE_HOME there changes under them).
fn file(name: &str) -> PathBuf {
    let dir = if cfg!(test) { PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cue-test-host-keys") } else { crate::server::cue_dir().join("host-keys") };
    dir.join(format!("{:016x}", fnv(name.as_bytes())))
}

/// FNV-1a: the same for a name in every build (a file name, not a secret).
fn fnv(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ u64::from(*x)).wrapping_mul(0x0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_key_is_32_random_bytes_and_one_kept_is_read_back_yours_only() {
        let (a, b) = (new_key(), new_key());
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
        let name = format!("/tmp/test-host-{}", std::process::id());
        assert_eq!(load(&name), None);
        store(&name, &a).unwrap();
        store(&name, &b).unwrap();
        assert_eq!(load(&name), Some(b));
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(file(&name)).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_file(file(&name));
    }
}
