use std::env;
use std::ffi::OsString;
use std::io::stderr;
use std::process::ExitCode;

use bugbite::config::Config;
use clap::{Parser, error::ErrorKind};
use clap_verbosity_flag::{Verbosity, WarnLevel};
use tracing_log::AsTrace;

use crate::macros::wrapped_doc;
use crate::subcmds::Subcommand;

mod client;
mod macros;
mod service;
mod subcmds;
mod utils;

fn enable_logging(cmd: &Command) {
    let level = cmd.verbosity.log_level_filter();

    // create custom log event formatter
    let format = tracing_subscriber::fmt::format()
        .with_level(true)
        .with_target(true)
        .without_time()
        .compact();

    // create formatting subscriber that uses stderr
    let mut subscriber = tracing_subscriber::fmt()
        .event_format(format)
        .with_max_level(level.as_trace())
        .with_writer(stderr);

    // forcibly enable or disable subscriber output color
    if let Some(value) = cmd.color {
        subscriber = subscriber.with_ansi(value);
    }

    // initialize global subscriber
    subscriber.init();
}

#[derive(Parser, Debug)]
#[command(
    name = env!("CARGO_BIN_NAME"),
    version = bugbite::version::SHORT,
    long_version = bugbite::version::LONG,
    about = "command line tool for mangling bugs, issues, and tickets",
    disable_help_subcommand = true,
    help_template = wrapped_doc!("
        {before-help}{name} {version}

        {about}

        {usage-heading} {usage}

        {all-args}{after-help}
    ")
)]
pub(crate) struct Command {
    #[clap(flatten)]
    verbosity: Verbosity<WarnLevel>,

    /// Enable/disable color support
    #[arg(long, value_name = "BOOL", hide_possible_values = true, global = true)]
    color: Option<bool>,

    #[command(subcommand)]
    subcmd: Subcommand,
}

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    // TODO: drop this once stable rust supports `unix_sigpipe`,
    // see https://github.com/rust-lang/rust/issues/97889.
    //
    // Reset SIGPIPE to the default behavior since rust ignores it by default.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    let config = Config::from_env()?;

    // parse command, injecting default service variant if missing
    let cmd = match Command::try_parse() {
        Ok(value) => value,
        // unspecified service subcommand, try injecting from default connection
        Err(e)
            if e.kind() == ErrorKind::InvalidSubcommand
                && let Some(service) = config.service() =>
        {
            let mut raw_args: Vec<OsString> = env::args_os().collect();
            raw_args.insert(1, OsString::from(service.as_ref()));
            Command::parse_from(raw_args)
        }
        Err(e) => e.exit(),
    };

    // enable logging support
    enable_logging(&cmd);

    cmd.subcmd.run(&config).await
}

#[cfg(test)]
mod tests {
    use std::fs;

    use bugbite::test::{build_path, reset_stdin};

    use super::*;

    macro_rules! doc_test {
        ($name:ident, $stem:literal) => {
            #[test]
            fn $name() {
                run_doc_test($stem);
            }
        };
    }

    include!(concat!(env!("OUT_DIR"), "/doc_tests.rs"));

    fn run_doc_test(stem: &str) {
        let path = build_path!(env!("CARGO_MANIFEST_DIR"), "doc", format!("{stem}.adoc"));
        let cmd_str = stem.replace('-', " ");
        let doc = fs::read_to_string(&path).unwrap();
        let name = path.file_name().unwrap();

        // determine if a string matches the target command
        let matches_cmd = |s: &str| {
            s.strip_prefix(&cmd_str)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        };

        for (lineno, line) in doc.lines().enumerate().filter(|(_, x)| x.starts_with(' ')) {
            for cmd in line.trim().split(" | ").filter(|x| matches_cmd(x)) {
                let args = shlex::split(cmd).unwrap();
                match Command::try_parse_from(args) {
                    Err(e) => {
                        panic!(
                            "failed parsing: {cmd}\nfile: {}, line {}\n{e}",
                            name.display(),
                            lineno + 1
                        );
                    }
                    Ok(cmd) => {
                        // verify Debug is derived for all commands
                        let _ = format!("{cmd:?}");
                    }
                }
                reset_stdin();
            }
        }
    }
}
