use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use wiremock::{Match, Mock, MockServer, ResponseTemplate, matchers};

use crate::args::maybe_stdin::STDIN_HAS_BEEN_USED;
use crate::config::Config;

#[cfg(feature = "test-bugzilla")]
pub mod bugzilla;

#[cfg(test)]
mod internal;
#[cfg(test)]
pub(crate) use internal::*;

/// Reset standard input argument usage flag.
pub fn reset_stdin() {
    STDIN_HAS_BEEN_USED.store(false, Ordering::SeqCst);
}

/// Path to the bundled test data.
pub static TESTDATA_PATH: std::sync::LazyLock<PathBuf> =
    std::sync::LazyLock::new(|| build_path!(env!("CARGO_MANIFEST_DIR"), "testdata"));

/// Path to the bundled test config dir.
pub static TEST_CONFIG_DIR: std::sync::LazyLock<PathBuf> =
    std::sync::LazyLock::new(|| TESTDATA_PATH.join("config"));

/// Config object for the bundled test config dir.
pub static TEST_CONFIG: std::sync::LazyLock<Config> =
    std::sync::LazyLock::new(|| Config::builder().dir(&*TEST_CONFIG_DIR).build().unwrap());

pub struct TestServer {
    server: MockServer,
    uri: String,
}

impl TestServer {
    pub async fn new() -> Self {
        let server = MockServer::start().await;
        let uri = server.uri();
        Self { server, uri }
    }

    pub fn uri(&self) -> &str {
        &self.uri
    }

    pub async fn respond_match<M, P>(&self, matcher: M, status: u16, path: P)
    where
        M: 'static + Match,
        P: AsRef<Path>,
    {
        let path = path.as_ref();
        let json = fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("invalid path: {}: {e}", path.display())); // coverage: ignore
        let template =
            ResponseTemplate::new(status).set_body_raw(json.as_bytes(), "application/json");
        Mock::given(matcher)
            .respond_with(template)
            .mount(&self.server)
            .await;
    }

    pub async fn respond<P: AsRef<Path>>(&self, status: u16, path: P) {
        self.respond_match(matchers::any(), status, path).await
    }

    pub async fn respond_custom<M>(&self, matcher: M, response: ResponseTemplate)
    where
        M: 'static + Match,
    {
        Mock::given(matcher)
            .respond_with(response)
            .mount(&self.server)
            .await;
    }

    pub async fn reset(&self) {
        self.server.reset().await;
    }
}

/// Build a [`PathBuf`] path from a base and components.
#[macro_export]
macro_rules! build_path {
    ($base:expr, $($segment:expr),+) => {{
        let mut base: ::std::path::PathBuf = $base.into();
        $(base.push($segment);)*
        base
    }}
}
pub use build_path;

/// Verify two, ordered iterables are equal.
#[macro_export]
macro_rules! assert_ordered_eq {
    ($iter1:expr, $iter2:expr, $msg:expr) => {{
        let a: Vec<_> = $iter1.into_iter().collect();
        let b: Vec<_> = $iter2.into_iter().collect();
        let msg = $msg;
        assert_eq!(a, b, "{msg}");
    }};

    ($iter1:expr, $iter2:expr $(,)?) => {{
        assert_ordered_eq!($iter1, $iter2, "");
    }};
}
pub use assert_ordered_eq;

/// Verify two, unordered iterables contain the same elements.
#[macro_export]
macro_rules! assert_unordered_eq {
    ($iter1:expr, $iter2:expr, $msg:expr) => {{
        let mut a: Vec<_> = $iter1.into_iter().collect();
        let mut b: Vec<_> = $iter2.into_iter().collect();
        a.sort();
        b.sort();
        let msg = $msg;
        assert_eq!(a, b, "{msg}");
    }};

    ($iter1:expr, $iter2:expr $(,)?) => {{
        assert_unordered_eq!($iter1, $iter2, "");
    }};
}
pub use assert_unordered_eq;

/// Assert an error matches a given regular expression for testing.
#[macro_export]
macro_rules! assert_err_re {
    ($err:expr, $x:expr) => {
        $crate::test::assert_err_re!($err, $x, "");
    };
    ($err:expr, $re:expr, $msg:expr) => {
        let s = $err.to_string();
        let re = ::regex::Regex::new($re.as_ref()).unwrap();
        let err_msg = format!("{s:?} does not match regex: {:?}", $re);
        if $msg.is_empty() {
            assert!(re.is_match(&s), "{}", err_msg);
        } else {
            assert!(re.is_match(&s), "{}", format!("{err_msg}: {}", $msg));
        }
    };
}
pub use assert_err_re;

/// Builds an [`assert_cmd::Command`] for `bin` from pre-tokenized arguments
/// with an isolated test environment.
#[doc(hidden)]
pub fn build_cmd<I, S>(bin: &str, args: I) -> assert_cmd::Command
where
    I: IntoIterator<Item = S>,
    S: AsRef<str> + AsRef<OsStr>,
{
    let mut args = args.into_iter();
    let mut cmd = match args.next().as_ref().map(AsRef::as_ref) {
        Some("bite") => assert_cmd::Command::new(bin),
        Some(x) => panic!("unknown command: {x}"), // coverage: ignore
        None => panic!("invalid command"),         // coverage: ignore
    };
    cmd.args(args);

    // isolate from developer environment
    for (key, _) in std::env::vars_os() {
        if key.to_str().is_some_and(|k| k.starts_with("BUGBITE_")) {
            cmd.env_remove(key);
        }
    }

    // load the bundled test config
    cmd.env("BUGBITE_CONFIG_DIR", &*TEST_CONFIG_DIR);

    // disable persistent service cache
    cmd.env("BUGBITE_CACHE_DIR", "");

    // avoid spawning a real browser or editor by default
    cmd.envs([("EDITOR", "true"), ("BROWSER", "true")]);

    // use a default terminal width for tests
    cmd.env("COLUMNS", "90");

    // override any system proxy settings
    cmd.env("BUGBITE_PROXY", "none");

    cmd
}

/// Builds an [`assert_cmd::Command`] for `bin` by splitting a shell-like command string.
#[doc(hidden)]
pub fn build_cmd_str(bin: &str, s: &str) -> assert_cmd::Command {
    build_cmd(bin, shlex::split(s).unwrap_or_default())
}

/// Constructs a `bite` test command from a format string or pre-split arguments.
///
/// # Forms
/// - `cmd!("bite get bugzilla {}", id)` formats and splits the string via `shlex`.
/// - `cmd!(args: iter)` passes pre-tokenized arguments directly without re-splitting.
#[macro_export]
macro_rules! cmd {
    (args: $args:expr) => {
        $crate::test::build_cmd(env!("CARGO_BIN_EXE_bite"), $args)
    };
    ($($arg:tt)*) => {
        $crate::test::build_cmd_str(env!("CARGO_BIN_EXE_bite"), &format!($($arg)*))
    };
}
pub use cmd;

/// Extension methods for configuring an [`assert_cmd::Command`] against a [`TestServer`].
pub trait TestCommandExt {
    /// Points `BUGBITE_CONNECTION` at `server`.
    fn server(&mut self, server: &TestServer) -> &mut Self;

    /// Points `BUGBITE_CONNECTION` at `server` and sets default test credentials.
    fn server_with_auth(&mut self, server: &TestServer) -> &mut Self;

    /// Runs the command attached to a 90x24 pseudo-terminal.
    #[cfg(target_os = "linux")]
    fn assert_with_tty(&mut self) -> assert_cmd::assert::Assert;
}

#[cfg(target_os = "linux")]
fn open_pty() -> (std::os::fd::OwnedFd, std::os::fd::OwnedFd) {
    use std::os::fd::AsRawFd;

    use rustix::pty::{OpenptFlags, grantpt, ioctl_tiocgptpeer, openpt};
    use rustix::termios::{
        OptionalActions, OutputModes, Winsize, tcgetattr, tcsetattr, tcsetwinsize,
    };

    let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC;
    let controller = openpt(flags).expect("failed to open PTY controller");
    grantpt(&controller).expect("failed to grant PTY");
    assert_eq!(
        unsafe { libc::unlockpt(controller.as_raw_fd()) },
        0,
        "failed to unlock PTY"
    );

    let user = ioctl_tiocgptpeer(&controller, flags).expect("failed to open PTY user");

    // Disable ONLCR so `\n` is preserved as-is instead of being translated to `\r\n`.
    let mut termios = tcgetattr(&user).expect("failed to get PTY termios");
    termios.output_modes.remove(OutputModes::ONLCR);
    tcsetattr(&user, OptionalActions::Now, &termios).expect("failed to set PTY termios");

    let winsize = Winsize {
        ws_row: 24,
        ws_col: 90,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    tcsetwinsize(&user, winsize).expect("failed to set PTY winsize");

    (controller, user)
}

impl TestCommandExt for assert_cmd::Command {
    fn server(&mut self, server: &TestServer) -> &mut Self {
        self.env("BUGBITE_CONNECTION", server.uri())
    }

    fn server_with_auth(&mut self, server: &TestServer) -> &mut Self {
        self.server(server).envs([
            ("BUGBITE_CONNECTION_USER", "bugbite@bugbite.test"),
            ("BUGBITE_CONNECTION_PASSWORD", "bugbite"),
            ("BUGBITE_CONNECTION_KEY", "bugbite"),
        ])
    }

    #[cfg(target_os = "linux")]
    fn assert_with_tty(&mut self) -> assert_cmd::assert::Assert {
        use std::fs::File;
        use std::io::Read;
        use std::process::{Command, Output, Stdio};

        // Spawn the command with its stdio attached to the PTY user endpoints.
        // Scoped so the parent drops its user FD handles immediately after spawn,
        // allowing the controller readers to detect EOF once the child exits.
        let (mut child, stdout_ctrl, stderr_ctrl) = {
            let (stdout_ctrl, stdout_user) = open_pty();
            let (stderr_ctrl, stderr_user) = open_pty();
            let stdin_user = stdout_user.try_clone().expect("failed to clone stdin fd");

            let mut cmd = Command::new(self.get_program());
            cmd.args(self.get_args());
            if let Some(dir) = self.get_current_dir() {
                cmd.current_dir(dir);
            }

            // replay all env sets and removals recorded on assert_cmd::Command
            for (key, val) in self.get_envs() {
                match val {
                    Some(val) => {
                        cmd.env(key, val);
                    }
                    None => {
                        cmd.env_remove(key);
                    }
                }
            }

            cmd.stdin(Stdio::from(stdin_user));
            cmd.stdout(Stdio::from(stdout_user));
            cmd.stderr(Stdio::from(stderr_user));

            let child = cmd.spawn().expect("failed to spawn command in PTY");
            (child, stdout_ctrl, stderr_ctrl)
        };

        // Drain each PTY controller concurrently on a background thread so neither buffer
        // fills and blocks the child before `wait()`.
        let read_pty = |mut file: File| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                match file.read_to_end(&mut buf) {
                    Ok(_) => {}
                    Err(e) if e.raw_os_error() == Some(5) => {} // Linux EIO on PTY close
                    Err(e) => panic!("failed to read PTY output: {e}"),
                }
                buf
            })
        };

        let stdout_handle = read_pty(File::from(stdout_ctrl));
        let stderr_handle = read_pty(File::from(stderr_ctrl));
        let status = child.wait().expect("failed to wait on PTY child");
        let stdout = stdout_handle.join().unwrap();
        let stderr = stderr_handle.join().unwrap();

        assert_cmd::assert::Assert::new(Output {
            status,
            stdout,
            stderr,
        })
    }
}
