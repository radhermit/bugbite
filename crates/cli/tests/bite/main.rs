use std::env;
use std::sync::LazyLock;

use bugbite::test::{build_path, cmd};
use camino::Utf8PathBuf;
use predicates::prelude::*;

mod completion;
mod doc;
mod service;
mod show;

pub(crate) static TEST_DATA_PATH: LazyLock<Utf8PathBuf> =
    LazyLock::new(|| build_path!(env!("CARGO_MANIFEST_DIR"), "testdata"));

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
