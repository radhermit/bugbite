use std::path::PathBuf;
use std::sync::LazyLock;

use bugbite::test::cmd;
use predicates::prelude::*;

mod get;
mod search;

static TEST_DATA: LazyLock<PathBuf> =
    LazyLock::new(|| crate::TEST_DATA_PATH.join("bugbite/redmine"));
static TEST_OUTPUT: LazyLock<PathBuf> =
    LazyLock::new(|| crate::TEST_DATA_PATH.join("output/redmine"));

#[test]
fn help() {
    for opt in ["-h", "--help"] {
        cmd!("bite redmine")
            .arg(opt)
            .assert()
            .stdout(predicate::str::is_empty().not())
            .stderr("")
            .success();
    }
}

#[test]
fn invalid_service_type() {
    for opt in ["-c", "--connection"] {
        cmd!("bite redmine")
            .args([opt, "bugzilla-test"])
            .args(["search", "test"])
            .assert()
            .stdout("")
            .stderr(predicate::str::contains("invalid service type: bugzilla"))
            .failure();
    }
}

#[test]
fn unknown_connection() {
    for opt in ["-c", "--connection"] {
        cmd!("bite redmine")
            .args([opt, "unknown"])
            .args(["search", "test"])
            .assert()
            .stdout("")
            .stderr(predicate::str::contains("unknown connection: unknown"))
            .failure();
    }
}
