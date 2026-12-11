use std::process::Command;
use std::{env, str};

use camino::{Utf8Path, Utf8PathBuf};

use crate::Error;

/// Return the user config directory, or `None` when disabled.
///
/// Uses `BUGBITE_CONFIG_DIR` if set; an empty value or `"false"` (case-insensitive)
/// disables user config loading. Otherwise appends `bugbite` to the platform config
/// directory (`XDG_CONFIG_HOME` or `$HOME/.config` on Linux, `Application Support` on
/// macOS, Roaming `AppData` on Windows).
pub fn config_dir() -> crate::Result<Option<Utf8PathBuf>> {
    if let Ok(val) = env::var("BUGBITE_CONFIG_DIR") {
        if val.is_empty() || val.eq_ignore_ascii_case("false") {
            return Ok(None);
        }
        return Ok(Some(Utf8PathBuf::from(val)));
    }

    let config_dir = dirs::config_dir()
        .ok_or_else(|| Error::InvalidValue("failed getting config directory".to_string()))?;
    let config_dir = Utf8PathBuf::from_path_buf(config_dir)
        .map_err(|e| Error::InvalidValue(format!("invalid bugbite config directory: {e:?}")))?;

    Ok(Some(config_dir.join("bugbite")))
}

/// Get the current working directory as an absolute [`Utf8PathBuf`].
pub fn current_dir() -> crate::Result<Utf8PathBuf> {
    Utf8PathBuf::from(".")
        .canonicalize_utf8()
        .map_err(|e| Error::InvalidValue(format!("invalid current working directory: {e}")))
}

/// Try to get the MIME type of a file path using the `file` utility.
///
/// Note that `file` can misidentify plain text file types as various text/* subtypes depending
/// on formatting within the file.
pub(crate) fn get_mime_type<P: AsRef<Utf8Path>>(path: P) -> crate::Result<String> {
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
