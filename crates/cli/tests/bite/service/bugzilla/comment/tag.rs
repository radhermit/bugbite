use bugbite::test::{TestCommandExt, TestServer, cmd};
use predicates::prelude::*;

use crate::service::bugzilla::TEST_DATA;

#[tokio::test]
async fn required_args() {
    let server = TestServer::new().await;

    // missing IDs
    cmd!("bite bugzilla comment tag")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains(
            "required arguments were not provided",
        ))
        .failure()
        .code(2);

    // missing --tags or --untag
    cmd!("bite bugzilla comment tag 1")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("no tags specified"))
        .failure()
        .code(1);
}

#[tokio::test]
async fn nonexistent_bug() {
    let server = TestServer::new().await;

    server
        .respond(404, TEST_DATA.join("errors/nonexistent-bug.json"))
        .await;

    cmd!("bite bugzilla comment tag 1 -u")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::diff("Error: bugzilla: Bug #1 does not exist.").trim())
        .failure();
}

#[tokio::test]
async fn nonexistent_comments() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("comment/get/nonexistent.json"))
        .await;

    cmd!("bite bugzilla comment tag 1 -u")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}
