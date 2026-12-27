use std::env;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Duration;

use bugbite::test::{TestCommandExt, TestServer, cmd};
use predicates::prelude::*;
use wiremock::{ResponseTemplate, matchers};

mod attachment;
mod comment;
mod create;
mod fields;
mod get;
mod history;
mod search;
mod update;
mod user;
mod version;

static TEST_DATA: LazyLock<PathBuf> =
    LazyLock::new(|| crate::TEST_DATA_PATH.join("bugbite/bugzilla"));
static TEST_OUTPUT: LazyLock<PathBuf> =
    LazyLock::new(|| crate::TEST_DATA_PATH.join("output/bugzilla"));

#[test]
fn help() {
    for opt in ["-h", "--help"] {
        cmd!("bite bugzilla")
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
        cmd!("bite bugzilla")
            .args([opt, "ruby"])
            .args(["search", "test"])
            .assert()
            .stdout("")
            .stderr(predicate::str::contains("invalid service type: redmine"))
            .failure();
    }
}

#[test]
fn unknown_connection() {
    for opt in ["-c", "--connection"] {
        cmd!("bite bugzilla")
            .args([opt, "unknown"])
            .args(["search", "test"])
            .assert()
            .stdout("")
            .stderr(predicate::str::contains("unknown connection: unknown"))
            .failure();
    }
}

// timeout support works at a global session level, but only a specific request is tested here
#[tokio::test]
async fn timeout() {
    let server = TestServer::new().await;
    let delay = Duration::from_secs(1);
    let template = ResponseTemplate::new(200).set_delay(delay);
    server.respond_custom(matchers::any(), template).await;

    cmd!("bite bugzilla -t 0.25 get 1")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("Error: request timed out\n")
        .failure();
}

#[tokio::test]
async fn proxy() {
    let server = TestServer::new().await;

    for opt in ["-P", "--proxy"] {
        server.reset().await;

        // invalid
        cmd!("bite bugzilla")
            .args([opt, "http://"])
            .args(["get", "1"])
            .assert()
            .stdout("")
            .stderr(predicate::str::diff("Error: invalid proxy URL: http://").trim())
            .failure();

        // missing
        cmd!("bite bugzilla")
            .env("BUGBITE_CONNECTION", "http://fake.bugbite.proxy")
            .args([opt, server.uri()])
            .args(["get", "1"])
            .assert()
            .stdout("")
            .stderr(predicate::str::diff("Error: client request failed (404 Not Found)").trim())
            .failure();

        server.respond(200, TEST_DATA.join("search/ids.json")).await;

        // valid
        cmd!("bite bugzilla")
            .env("BUGBITE_CONNECTION", "http://fake.bugbite.proxy")
            .args([opt, server.uri()])
            .args(["search", "test", "--fields", "id"])
            .assert()
            .stdout(predicate::str::diff(indoc::indoc! {"
                924847
                924852
                924854
                924855
                924856
            "}))
            .stderr("")
            .success();
    }
}
