use bugbite::test::{TestCommandExt, TestServer, cmd};
use predicates::prelude::*;

use crate::service::bugzilla::TEST_DATA;

#[tokio::test]
async fn fields() {
    let server = TestServer::new().await;
    server
        .respond(200, TEST_DATA.join("fields/gentoo.json"))
        .await;

    cmd!("bite bugzilla fields")
        .server(&server)
        .assert()
        .stdout(predicate::str::is_empty().not())
        .stderr("")
        .success();
}
