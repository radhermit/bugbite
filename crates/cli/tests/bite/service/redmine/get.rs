use std::fs;
use std::time::Duration;

use bugbite::test::{TestCommandExt, TestServer, cmd};
use predicates::prelude::*;
use wiremock::{ResponseTemplate, matchers};

use crate::service::redmine::{TEST_DATA, TEST_OUTPUT};

#[test]
fn aliases() {
    for subcmd in ["g", "get"] {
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
fn required_args() {
    // missing IDs
    cmd!("bite redmine get")
        .assert()
        .stdout("")
        .stderr(predicate::str::contains(
            "required arguments were not provided",
        ))
        .failure()
        .code(2);
}

#[tokio::test]
async fn timeout() {
    let server = TestServer::new().await;
    let delay = Duration::from_secs(1);
    let template = ResponseTemplate::new(200).set_delay(delay);
    server.respond_custom(matchers::any(), template).await;

    cmd!("bite redmine -t 0.25 get 1")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("Error: request timed out\n")
        .failure();
}

#[tokio::test]
async fn single() {
    let server = TestServer::new().await;
    server.respond(200, TEST_DATA.join("get/single.json")).await;

    let expected = fs::read_to_string(TEST_OUTPUT.join("get/single-default")).unwrap();

    // pull ID from stdin
    cmd!("bite redmine get -")
        .write_stdin("1\n")
        .server(&server)
        .assert()
        .stdout(predicate::str::diff(expected.clone()))
        .stderr("")
        .success();

    // default output with all extra data
    cmd!("bite redmine get 1")
        .server(&server)
        .assert()
        .stdout(predicate::str::diff(expected))
        .stderr("")
        .success();

    server.reset().await;
    server
        .respond(200, TEST_DATA.join("get/single-no-comments.json"))
        .await;

    let expected = fs::read_to_string(TEST_OUTPUT.join("get/single-only")).unwrap();

    // without comments
    for opt in ["-C", "--no-comments"] {
        cmd!("bite redmine get 1")
            .arg(opt)
            .server(&server)
            .assert()
            .stdout(predicate::str::diff(expected.clone()))
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn browser() {
    let server = TestServer::new().await;
    server.respond(200, TEST_DATA.join("get/single.json")).await;

    for opt in ["-b", "--browser"] {
        cmd!("bite redmine get 1")
            .arg(opt)
            .env("BROWSER", "true")
            .server(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();
    }
}
