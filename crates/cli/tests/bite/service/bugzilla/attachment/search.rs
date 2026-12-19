use tempfile::tempdir;

use bugbite::test::{TestCommandExt, TestServer, cmd};
use predicates::prelude::*;

use crate::service::bugzilla::TEST_DATA;

#[test]
fn aliases() {
    for subcmd in ["s", "search"] {
        for opt in ["-h", "--help"] {
            cmd!("bite bugzilla attachment {subcmd} {opt}")
                .assert()
                .stdout(predicate::str::is_empty().not())
                .stderr("")
                .success();
        }
    }
}

#[tokio::test]
async fn nonexistent_bug() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    for opt in ["-i", "--id"] {
        cmd!("bite bugzilla attachment search")
            .server(&server)
            .args([opt, "1"])
            .assert()
            .stdout("")
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn template() {
    let server = TestServer::new().await;

    // output template to stdout
    cmd!("bite bugzilla attachment search -c 1d -n")
        .args(["--to", "-"])
        .server(&server)
        .assert()
        .stdout(predicate::str::diff("created = \"1d\"").trim())
        .stderr("")
        .success();

    let dir = tempdir().unwrap();
    let path = dir.path().join("template");
    let path = path.to_str().unwrap();

    // save template to a specific path
    cmd!("bite bugzilla attachment search -c 1d -n")
        .args(["--to", path])
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    // load template
    cmd!("bite bugzilla attachment search")
        .args(["--from", path])
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}
