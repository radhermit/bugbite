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
async fn single_user() {
    let server = TestServer::new().await;

    // authentication required
    cmd!("bite bugzilla user create test")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::diff("Error: authentication required").trim())
        .failure()
        .code(1);

    // invalid user
    server
        .respond(400, TEST_DATA.join("user/create/invalid-user.json"))
        .await;
    cmd!("bite bugzilla user create test")
        .server_with_auth(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("e-mail address"))
        .failure()
        .code(1);

    server.reset().await;

    // valid user
    server
        .respond(200, TEST_DATA.join("user/create/single.json"))
        .await;
    cmd!("bite bugzilla user create user@domain.com")
        .server_with_auth(&server)
        .assert()
        .stdout(predicate::str::diff("2").trim())
        .stderr("")
        .success();
}
