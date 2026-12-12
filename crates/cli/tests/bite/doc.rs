use std::fs;

use bugbite::test::{TestServer, build_path};
use camino_tempfile::tempdir;
use itertools::Itertools;

use crate::TEST_DATA_PATH;
use crate::command::cmd;

macro_rules! doc_test {
    ($name:ident, $stem:literal) => {
        #[tokio::test]
        async fn $name() {
            let path = build_path!(env!("CARGO_MANIFEST_DIR"), "doc", format!("{}.adoc", $stem));
            let doc = fs::read_to_string(&path).unwrap();
            run_doc_content($stem, &doc).await;
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/doc_tests.rs"));

#[tokio::test]
#[should_panic(expected = "failed running: bite bugzilla get --invalid-flag 123")]
async fn rejects_invalid_doc_command() {
    let bad_doc = "== EXAMPLES\n\n bite bugzilla get --invalid-flag 123\n";
    run_doc_content("bite-bugzilla-get", bad_doc).await;
}

async fn run_doc_content(stem: &str, doc: &str) {
    let cmd_args: Vec<_> = stem.split('-').collect();
    let cmd_str = cmd_args.join(" ");
    let data = TEST_DATA_PATH
        .join("bugbite")
        .join(cmd_args.iter().skip(1).join("/"))
        .join("valid");

    // skip commands without default, valid data response
    if !data.exists() {
        return;
    }

    let server = TestServer::new().await;
    server.respond(200, data).await;
    let tmp_dir = tempdir().unwrap();

    let run = |args: &[&str]| {
        cmd!(args: args)
            .current_dir(&tmp_dir)
            .env("BUGBITE_CONNECTION", server.uri())
            .env("BUGBITE_CONNECTION_USER", "bugbite@bugbite.test")
            .env("BUGBITE_CONNECTION_PASSWORD", "bugbite")
            .env("BUGBITE_CONNECTION_KEY", "bugbite")
            .assert()
    };

    // flag docs that support request templating
    let templates = doc.contains("template-options.adoc[]");
    let name = format!("{stem}.adoc");

    // determine if a string matches the target command
    let matches_cmd = |s: &str| {
        s.strip_prefix(&cmd_str)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    };

    for (lineno, line) in doc.lines().enumerate().filter(|(_, x)| x.starts_with(' ')) {
        for s in line.trim().split(" | ").filter(|x| matches_cmd(x)) {
            let args = shlex::split(s).unwrap();
            let args: Vec<_> = args.iter().map(String::as_str).collect();

            // skip commands reading from stdin
            if args.contains(&"-") {
                continue;
            }

            let cmd_result = run(&args);
            let output = cmd_result.get_output();
            let stderr = std::str::from_utf8(&output.stderr).unwrap().trim();
            // ignore command errors requiring multiple responses
            let invalid_response = stderr.starts_with("Error: failed to parse response: ");
            // ignore command errors trying to read files
            let missing_file = stderr.ends_with(": No such file or directory (os error 2)");
            if !output.status.success() && (!invalid_response && !missing_file) {
                panic!(
                    "failed running: {s}\nfile: {name}, line {}\nstderr: {stderr}",
                    lineno + 1
                );
            }

            // test templates for working commands
            if output.status.success()
                && templates
                && !(args.contains(&"--to") || args.contains(&"--from"))
            {
                let template = format!("template-{lineno}");

                // save template
                let mut save_args = args.clone();
                save_args.extend(["-n", "--to", &template]);
                if run(&save_args).try_success().is_err() {
                    panic!(
                        "failed saving template: {s}\nfile: {name}, line {}",
                        lineno + 1
                    );
                }

                // load template
                let mut load_args = args.clone();
                load_args.extend(["--from", &template]);
                if run(&load_args).try_success().is_err() {
                    panic!(
                        "failed loading template: {s}\nfile: {name}, line {}",
                        lineno + 1
                    );
                }
            }
        }
    }
}
