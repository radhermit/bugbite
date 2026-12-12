use bugbite::test::{TestCommandExt, TestServer, cmd};
use predicates::prelude::*;

use crate::service::bugzilla::TEST_DATA;

#[test]
fn required_args() {
    // missing IDs
    cmd!("bite bugzilla user get")
        .assert()
        .stdout("")
        .stderr(predicate::str::contains(
            "required arguments were not provided",
        ))
        .failure()
        .code(2);
}

#[tokio::test]
async fn nonexistent_user() {
    let server = TestServer::new().await;

    // email
    server
        .respond(200, TEST_DATA.join("user/get/nonexistent-email.json"))
        .await;
    cmd!("bite bugzilla user get nonexistent@domain.com")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(
            predicate::str::diff(
                "Error: bugzilla: There is no user named 'nonexistent@domain.com'.",
            )
            .trim(),
        )
        .failure();

    server.reset().await;

    // id
    server
        .respond(200, TEST_DATA.join("user/get/nonexistent-id.json"))
        .await;
    cmd!("bite bugzilla user get 123")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}

#[tokio::test]
async fn single_user() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("user/get/single-unauthenticated.json"))
        .await;

    // email
    cmd!("bite bugzilla user get user@domain.com")
        .server(&server)
        .assert()
        .stdout(predicate::str::diff("A User (user)").trim())
        .stderr("")
        .success();

    // pull email from stdin
    cmd!("bite bugzilla user get -")
        .write_stdin("user@domain.com\n")
        .server(&server)
        .assert()
        .stdout(predicate::str::diff("A User (user)").trim())
        .stderr("")
        .success();
}
