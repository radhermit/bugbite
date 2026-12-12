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
async fn name() {
    let server = TestServer::new().await;

    // authentication required
    cmd!("bite bugzilla user update user@domain.com -n test")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::diff("Error: authentication required").trim())
        .failure()
        .code(1);

    // single user
    server
        .respond(200, TEST_DATA.join("user/update/single-name.json"))
        .await;
    for opt in ["-n", "--name"] {
        cmd!("bite bugzilla user update user@domain.com")
            .args([opt, "test"])
            .server_with_auth(&server)
            .assert()
            .stdout(predicate::str::diff("123").trim())
            .stderr("")
            .success();
    }
}
