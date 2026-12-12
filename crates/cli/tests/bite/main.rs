use std::sync::LazyLock;
use std::{env, fs};

use bugbite::test::{TestServer, build_path};
use camino::Utf8PathBuf;
use predicates::prelude::*;

use command::cmd;

mod command;
mod completion;
mod doc;
mod service;
mod show;

pub(crate) static TEST_DATA_PATH: LazyLock<Utf8PathBuf> =
    LazyLock::new(|| build_path!(env!("CARGO_MANIFEST_DIR"), "testdata"));

async fn start_server() -> TestServer {
    let server = TestServer::new().await;
    unsafe { env::set_var("BUGBITE_CONNECTION", server.uri()) };
    server
}

async fn start_server_with_auth() -> TestServer {
    unsafe {
        env::set_var("BUGBITE_CONNECTION_USER", "bugbite@bugbite.test");
        env::set_var("BUGBITE_CONNECTION_PASSWORD", "bugbite");
        env::set_var("BUGBITE_CONNECTION_KEY", "bugbite");
    }

    start_server().await
}

/// Initialization for all test executables.
#[ctor::ctor(unsafe)]
fn initialize() {
    unsafe {
        // avoid spawning a real browser or editor by default
        env::set_var("EDITOR", "true");
        env::set_var("BROWSER", "true");

        // wipe bugbite-related environment variables
        for (key, _value) in env::vars() {
            if key.starts_with("BUGBITE_") {
                env::remove_var(key);
            }
        }
    }
}

#[test]
fn help() {
    for opt in ["-h", "--help"] {
        cmd!("bite")
            .arg(opt)
            .assert()
            .stdout(predicate::str::is_empty().not())
            .stderr("")
            .success();
    }
}

#[test]
fn version() {
    let version = env!("CARGO_PKG_VERSION");
    for opt in ["-V", "--version"] {
        cmd!("bite")
            .arg(opt)
            .assert()
            .stdout(predicate::str::contains(format!("bite {version}")))
            .stderr("")
            .success();
    }
}

#[test]
fn default_service() {
    // no connection specified
    cmd!("bite version")
        .env("BUGBITE_CONFIG_DIR", "")
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("error: unrecognized subcommand"))
        .failure()
        .code(2);

    // service subcommand can be skipped when default connection is set in config
    cmd!("bite version -h")
        .assert()
        .stdout(predicate::str::contains("bugzilla"))
        .stderr("")
        .success();

    // service subcommand can be skipped when connection is explicitly specified
    cmd!("bite version -h")
        .env("BUGBITE_CONNECTION", "bugzilla-test")
        .assert()
        .stdout(predicate::str::contains("bugzilla"))
        .stderr("")
        .success();
}
