/// Construct a bite command using a given argument string.
macro_rules! cmd {
    ($($arg:tt)*) => {{
        let args = format!($($arg)*);
        let mut args = shlex::split(&args).unwrap_or_default().into_iter();
        let mut cmd = match args.next().as_deref() {
            Some("bite") => assert_cmd::cargo::cargo_bin_cmd!("bite"),
            Some(x) => panic!("unknown command: {x}"),
            None => panic!("invalid command"),
        };
        cmd.args(args);
        // load test config
        cmd.env("BUGBITE_CONFIG_DIR", &*bugbite::test::TEST_CONFIG_DIR);
        cmd
    }};
}
pub(crate) use cmd;
