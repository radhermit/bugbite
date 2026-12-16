use std::fs;

use bugbite::test::{TestCommandExt, TestServer, cmd};
use predicates::prelude::*;

use crate::service::bugzilla::{TEST_DATA, TEST_OUTPUT};

#[test]
fn required_args() {
    // missing IDs
    cmd!("bite bugzilla comment get")
        .assert()
        .stdout("")
        .stderr(predicate::str::contains(
            "required arguments were not provided",
        ))
        .failure()
        .code(2);
}

#[tokio::test]
async fn nonexistent_bug() {
    let server = TestServer::new().await;

    server
        .respond(404, TEST_DATA.join("errors/nonexistent-bug.json"))
        .await;

    for opt in ["-i", "--item-ids"] {
        cmd!("bite bugzilla comment get 1")
            .arg(opt)
            .server(&server)
            .assert()
            .stdout("")
            .stderr(predicate::str::diff("Error: bugzilla: Bug #1 does not exist.").trim())
            .failure();
    }
}

#[tokio::test]
async fn nonexistent() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("comment/get/nonexistent.json"))
        .await;

    for opt in ["-i", "--item-ids"] {
        cmd!("bite bugzilla comment get 1")
            .arg(opt)
            .server(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn description() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("comment/get/description.json"))
        .await;
    let expected = fs::read_to_string(TEST_OUTPUT.join("comment/get/description")).unwrap();

    for opt in ["-i", "--item-ids"] {
        cmd!("bite bugzilla comment get 1")
            .arg(opt)
            .server(&server)
            .assert()
            .stdout(predicate::str::diff(expected.clone()))
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn single_bug() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("comment/get/single-bug.json"))
        .await;
    let expected = fs::read_to_string(TEST_OUTPUT.join("comment/get/single-bug")).unwrap();

    for opt in ["-i", "--item-ids"] {
        cmd!("bite bugzilla comment get 1")
            .arg(opt)
            .server(&server)
            .assert()
            .stdout(predicate::str::diff(expected.clone()))
            .stderr("")
            .success();

        // pull id from stdin
        cmd!("bite bugzilla comment get -")
            .arg(opt)
            .write_stdin("1\n")
            .server(&server)
            .assert()
            .stdout(predicate::str::diff(expected.clone()))
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn multiple_bugs() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("comment/get/multiple-bugs.json"))
        .await;
    let expected = fs::read_to_string(TEST_OUTPUT.join("comment/get/multiple-bugs")).unwrap();

    for opt in ["-i", "--item-ids"] {
        cmd!("bite bugzilla comment get 1 2")
            .arg(opt)
            .server(&server)
            .assert()
            .stdout(predicate::str::diff(expected.clone()))
            .stderr("")
            .success();

        // pull ids from stdin
        cmd!("bite bugzilla comment get -")
            .arg(opt)
            .write_stdin("1\n2\n")
            .server(&server)
            .assert()
            .stdout(predicate::str::diff(expected.clone()))
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn single_comment() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("comment/get/single.json"))
        .await;
    let expected = fs::read_to_string(TEST_OUTPUT.join("comment/get/single")).unwrap();

    cmd!("bite bugzilla comment get 1")
        .server(&server)
        .assert()
        .stdout(predicate::str::diff(expected.clone()))
        .stderr("")
        .success();

    // pull id from stdin
    cmd!("bite bugzilla comment get -")
        .write_stdin("1\n")
        .server(&server)
        .assert()
        .stdout(predicate::str::diff(expected.clone()))
        .stderr("")
        .success();
}
