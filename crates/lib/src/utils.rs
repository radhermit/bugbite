use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, str};

use crate::Error;

/// Resolve a directory path from an explicit override or a platform default fallback.
///
/// An empty override disables directory usage and returns `Ok(None)`. Otherwise requires the
/// resolved path—either the override or `<default>/bugbite`—to be absolute.
fn resolve_dir(
    override_val: Option<OsString>,
    default_fn: fn() -> Option<PathBuf>,
    kind: &str,
) -> crate::Result<Option<PathBuf>> {
    let path: PathBuf = match override_val {
        Some(val) if val.is_empty() => return Ok(None),
        Some(val) => val.into(),
        None => default_fn()
            .ok_or_else(|| Error::InvalidValue(format!("failed getting {kind} directory")))?
            .join("bugbite"),
    };

    if path.is_absolute() {
        Ok(Some(path))
    } else {
        Err(Error::InvalidValue(format!(
            "invalid {kind} directory: path must be absolute: {}",
            path.display()
        )))
    }
}

/// Return the cache directory, or `None` when disabled.
///
/// Uses `BUGBITE_CACHE_DIR` if set; an empty value disables cache usage. Otherwise appends
/// `bugbite` to the platform cache directory.
pub fn cache_dir() -> crate::Result<Option<PathBuf>> {
    let env_var = env::var_os("BUGBITE_CACHE_DIR");
    resolve_dir(env_var, dirs::cache_dir, "cache")
}

/// Return the user config directory, or `None` when disabled.
///
/// Uses `BUGBITE_CONFIG_DIR` if set; an empty value disables user config loading. Otherwise appends
/// `bugbite` to the platform config directory (`XDG_CONFIG_HOME` or `$HOME/.config` on Linux,
/// `Application Support` on macOS, Roaming `AppData` on Windows).
pub fn config_dir() -> crate::Result<Option<PathBuf>> {
    let env_var = env::var_os("BUGBITE_CONFIG_DIR");
    resolve_dir(env_var, dirs::config_dir, "config")
}

/// Try to detect data content type using `file`, then `infer`, falling back to
/// generic text-based vs binary data.
///
/// Note that `file` can misidentify plain text file types as various `text/*` subtypes
/// depending on formatting within the file.
///
/// # Errors
///
/// Returns [`Error::InvalidValue`] if `path` does not exist.
pub(crate) fn get_mime_type(path: &Path, data: &[u8]) -> crate::Result<String> {
    get_mime_type_with("file", path, data)
}

/// Detect data content type using the given `file`-compatible binary, falling back to `infer`
/// and UTF-8 inspection.
fn get_mime_type_with(cmd: &str, path: &Path, data: &[u8]) -> crate::Result<String> {
    if !path.exists() {
        return Err(Error::InvalidValue(format!(
            "nonexistent path: {}",
            path.display()
        )));
    }

    let file_mime = Command::new(cmd)
        .args(["-b", "-E", "--mime-type"])
        .arg(path)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mime = if let Some(mime) = file_mime {
        mime
    } else if let Some(kind) = infer::get(data) {
        kind.mime_type().to_string()
    } else if str::from_utf8(data).is_ok() {
        "text/plain".to_string()
    } else {
        "application/octet-stream".to_string()
    };

    Ok(mime)
}

/// Return true if a given file descriptor is a terminal/tty, otherwise false.
///
/// Allows overriding the return value for testing purposes.
#[macro_export]
macro_rules! is_terminal {
    ($fd:expr) => {
        std::io::IsTerminal::is_terminal($fd)
            || (cfg!(feature = "test") && std::env::var("BUGBITE_IS_TERMINAL").is_ok())
    };
}
pub use is_terminal;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_dir_empty_override_disables() {
        assert_eq!(
            resolve_dir(Some(OsString::new()), || None, "test").unwrap(),
            None
        );
    }

    #[test]
    fn resolve_dir_custom_override_is_used_verbatim() {
        let path = "/tmp/custom-bugbite";
        let dir = resolve_dir(Some(OsString::from(path)), || None, "test")
            .unwrap()
            .unwrap();
        assert_eq!(dir, PathBuf::from(path));
    }

    #[test]
    fn resolve_dir_relative_override_returns_error() {
        let err = resolve_dir(Some(OsString::from("relative/path")), || None, "test").unwrap_err();
        assert!(matches!(err, Error::InvalidValue(msg) if msg.contains("invalid test directory")));
    }

    #[test]
    fn resolve_dir_default_fallback() {
        let fallback = || Some(PathBuf::from("/tmp/default"));
        let dir = resolve_dir(None, fallback, "test").unwrap().unwrap();
        assert_eq!(dir, PathBuf::from("/tmp/default/bugbite"));
    }

    #[test]
    fn resolve_dir_missing_default_returns_error() {
        let err = resolve_dir(None, || None, "test").unwrap_err();
        assert!(matches!(err, Error::InvalidValue(msg) if msg == "failed getting test directory"));
    }

    #[cfg(unix)]
    #[test]
    fn resolve_dir_non_utf8() {
        use std::os::unix::ffi::OsStringExt;

        let non_utf8 = OsString::from_vec(vec![0xff, 0xfe]);
        assert!(resolve_dir(Some(non_utf8), || None, "test").is_err());
    }

    #[test]
    fn get_mime_type_detection() {
        // nonexistent file errors out
        let missing = Path::new("/nonexistent/bugbite/test/path");
        let err = get_mime_type(missing, b"ignored").unwrap_err();
        assert!(matches!(err, Error::InvalidValue(msg) if msg.contains("nonexistent path")));

        let manifest = Path::new(env!("CARGO_MANIFEST_PATH"));

        // primary `file` command succeeds on a real file
        let mime = get_mime_type(manifest, b"ignored").unwrap();
        assert!(mime.starts_with("text/"), "unexpected mime: {mime}");

        // missing binary -> falls back to `infer` magic bytes (PNG header)
        let png_header = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
        assert_eq!(
            get_mime_type_with("bugbite-file-cmd", manifest, png_header).unwrap(),
            "image/png"
        );

        // missing binary -> falls back to valid UTF-8 (`text/plain`)
        assert_eq!(
            get_mime_type_with("bugbite-file-cmd", manifest, b"hello world\n").unwrap(),
            "text/plain"
        );

        // missing binary + unknown magic + invalid UTF-8 -> `application/octet-stream`
        assert_eq!(
            get_mime_type_with("bugbite-file-cmd", manifest, &[0xff, 0xfe, 0xfd]).unwrap(),
            "application/octet-stream"
        );
    }
}
