use bugbite::test::{TestCommandExt, TestServer, cmd};
use predicates::prelude::*;
use tempfile::tempdir;

use crate::service::redmine::TEST_DATA;

#[test]
fn aliases() {
    for subcmd in ["s", "search"] {
        for opt in ["-h", "--help"] {
            cmd!("bite redmine")
                .arg(subcmd)
                .arg(opt)
                .assert()
                .stdout(predicate::str::is_empty().not())
                .stderr("")
                .success();
        }
    }
}

#[test]
fn invalid_ids() {
    cmd!("bite redmine search")
        .args(["--id", "id"])
        .assert()
        .stdout("")
        .stderr(predicate::str::is_empty().not())
        .failure()
        .code(2);
}

#[test]
fn multiple_stdin() {
    cmd!("bite redmine search --id - -")
        .write_stdin("12345\n")
        .assert()
        .stdout("")
        .stderr(predicate::str::contains(
            "stdin argument used more than once",
        ))
        .failure()
        .code(2);
}

#[tokio::test]
async fn no_matches() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    for opt in ["", "-v", "--verbose"] {
        cmd!("bite redmine search nonexistent")
            .arg(opt)
            .server(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn template() {
    let server = TestServer::new().await;

    let dir = tempdir().unwrap();
    let path = dir.path().join("template");
    let path = path.to_str().unwrap();

    // create template
    cmd!("bite redmine search --dry-run test")
        .args(["--to", path])
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    cmd!("bite redmine search")
        .args(["--from", path])
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}

#[tokio::test]
async fn browser() {
    let server = TestServer::new().await;

    for opt in ["-b", "--browser"] {
        cmd!("bite redmine search test")
            .arg(opt)
            .env("BROWSER", "true")
            .server(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();
    }
}
