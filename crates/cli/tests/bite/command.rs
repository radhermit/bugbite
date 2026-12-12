/// Construct a `bite` command from either a format string or pre-split arguments.
///
/// # Forms
/// - `cmd!("bite get bugzilla {}", id)` formats and splits the string via `shlex`.
/// - `cmd!(args: iter)` passes pre-tokenized arguments directly without re-splitting.
macro_rules! cmd {
    (args: $args:expr) => {{
        let mut args = $args.into_iter();
        let mut cmd = match args.next().as_ref().map(AsRef::as_ref) {
            Some("bite") => assert_cmd::cargo::cargo_bin_cmd!("bite"),
            Some(x) => panic!("unknown command: {x}"),
            None => panic!("invalid command"),
        };
        cmd.args(args);
        // load test config
        cmd.env("BUGBITE_CONFIG_DIR", &*bugbite::test::TEST_CONFIG_DIR);
        cmd
    }};
    ($($arg:tt)*) => {{
        let args = format!($($arg)*);
        cmd!(args: shlex::split(&args).unwrap_or_default())
    }};
}
pub(crate) use cmd;
