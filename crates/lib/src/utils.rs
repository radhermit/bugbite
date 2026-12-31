use std::ffi::OsString;
use std::path::{Path, PathBuf, absolute};
use std::process::Command;
use std::{env, str};

use crate::Error;

/// Return the cache directory, or `None` when disabled.
///
/// Uses `BUGBITE_CACHE_DIR` if set; an empty value disables cache usage. Otherwise appends
/// `bugbite` to the platform cache directory.
pub fn cache_dir() -> crate::Result<Option<PathBuf>> {
    cache_dir_from(env::var_os("BUGBITE_CACHE_DIR"))
}

/// Resolve the cache directory from an explicit override value instead of reading the environment.
fn cache_dir_from(override_val: Option<OsString>) -> crate::Result<Option<PathBuf>> {
    let path = match override_val {
        Some(val) if val.is_empty() => return Ok(None),
        Some(val) => val.into(),
        None => dirs::cache_dir()
            .ok_or_else(|| Error::InvalidValue("failed getting cache directory".to_string()))?
            .join("bugbite"),
    };

    absolute(path)
        .map(Some)
        .map_err(|e| Error::InvalidValue(format!("invalid cache directory: {e}")))
}

/// Return the user config directory, or `None` when disabled.
///
/// Uses `BUGBITE_CONFIG_DIR` if set; an empty value disables user config loading. Otherwise appends
/// `bugbite` to the platform config directory (`XDG_CONFIG_HOME` or `$HOME/.config` on Linux,
/// `Application Support` on macOS, Roaming `AppData` on Windows).
pub fn config_dir() -> crate::Result<Option<PathBuf>> {
    config_dir_from(env::var_os("BUGBITE_CONFIG_DIR"))
}

/// Resolve the config directory from an explicit override value instead of reading the environment.
fn config_dir_from(override_val: Option<OsString>) -> crate::Result<Option<PathBuf>> {
    let path = match override_val {
        Some(val) if val.is_empty() => return Ok(None),
        Some(val) => val.into(),
        None => dirs::config_dir()
            .ok_or_else(|| Error::InvalidValue("failed getting config directory".to_string()))?
            .join("bugbite"),
    };

    absolute(path)
        .map(Some)
        .map_err(|e| Error::InvalidValue(format!("invalid config directory: {e}")))
}

/// Get the current working directory as an absolute [`PathBuf`].
pub fn current_dir() -> crate::Result<PathBuf> {
    PathBuf::from(".")
        .canonicalize()
        .map_err(|e| Error::InvalidValue(format!("invalid current working directory: {e}")))
}

/// Try to get the MIME type of a file path using the `file` utility.
///
/// Note that `file` can misidentify plain text file types as various text/* subtypes depending
/// on formatting within the file.
pub(crate) fn get_mime_type<P: AsRef<Path>>(path: P) -> crate::Result<String> {
    let output = Command::new("file")
        .args(["-b", "--mime-type"])
        .arg(path.as_ref())
        .output()?;

    match str::from_utf8(&output.stdout).map(|s| s.trim()) {
        Ok(s) if !s.is_empty() => Ok(s.to_string()),
        _ => Err(Error::InvalidValue(
            "file command returned invalid value".to_string(),
        )),
    }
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
    fn config_dir_empty_override_disables() {
        assert_eq!(config_dir_from(Some(OsString::new())).unwrap(), None);
    }

    #[test]
    fn config_dir_custom_override_is_used_verbatim() {
        let dir = config_dir_from(Some(OsString::from("/tmp/custom-bugbite")))
            .unwrap()
            .unwrap();
        assert_eq!(dir, PathBuf::from("/tmp/custom-bugbite"));
    }

    #[test]
    fn config_dir_none_override_appends_bugbite() {
        if let Some(expected_base) = dirs::config_dir() {
            let dir = config_dir_from(None).unwrap().unwrap();
            assert_eq!(dir, expected_base.join("bugbite"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn config_dir_non_utf8() {
        use std::os::unix::ffi::OsStringExt;

        let non_utf8 = OsString::from_vec(vec![0xff, 0xfe]);
        assert!(config_dir_from(Some(non_utf8)).is_ok());
    }
}
