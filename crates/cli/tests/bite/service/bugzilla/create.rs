use bugbite::test::{TestCommandExt, TestServer, cmd};
use predicates::prelude::*;
use tempfile::tempdir;
use wiremock::matchers;

use crate::service::bugzilla::TEST_DATA;

macro_rules! default_cmd {
    () => {
        bugbite::test::cmd!("bite bugzilla create")
            .args(["--component", "TestComponent"])
            .args(["--product", "TestProduct"])
            .args(["--summary", "summary"])
            .args(["--description", "description"])
    };
}

#[test]
fn aliases() {
    for subcmd in ["c", "create"] {
        for opt in ["-h", "--help"] {
            cmd!("bite bugzilla {subcmd} {opt}")
                .assert()
                .stdout(predicate::str::is_empty().not())
                .stderr("")
                .success();
        }
    }
}

#[tokio::test]
async fn required_args() {
    let server = TestServer::new().await;

    // missing fields
    let err = "Error: missing required fields: component, description, product, summary";
    cmd!("bite bugzilla create")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::diff(err).trim())
        .failure()
        .code(1);
}

#[tokio::test]
async fn auth_required() {
    let server = TestServer::new().await;
    server
        .respond(200, TEST_DATA.join("create/creation.json"))
        .await;

    default_cmd!()
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::diff("Error: authentication required").trim())
        .failure()
        .code(1);
}

#[tokio::test]
async fn creation() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("create/creation.json"))
        .await;

    // default output
    default_cmd!()
        .server_with_auth(&server)
        .assert()
        .stdout(predicate::str::diff("123").trim())
        .stderr("")
        .success();

    // verbose terminal output
    default_cmd!()
        .server_with_auth(&server)
        .arg("-v")
        .env("BUGBITE_IS_TERMINAL", "1")
        .assert()
        .stdout(predicate::str::diff("Created bug 123").trim())
        .stderr("")
        .success();
}

#[tokio::test]
async fn from_bug() {
    let server = TestServer::new().await;

    server
        .respond_match(
            matchers::path("/rest/bug/12345"),
            200,
            TEST_DATA.join("get/single-bug.json"),
        )
        .await;
    server
        .respond_match(
            matchers::path("/rest/bug"),
            200,
            TEST_DATA.join("create/creation.json"),
        )
        .await;

    // description and summary must be specified
    let err = "Error: missing required fields: description, summary";
    cmd!("bite bugzilla create")
        .args(["--from-bug", "12345"])
        .server_with_auth(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::diff(err).trim())
        .failure()
        .code(1);

    // valid
    cmd!("bite bugzilla create")
        .args(["--from-bug", "12345"])
        .args(["--description", "description"])
        .args(["--summary", "summary"])
        .server_with_auth(&server)
        .assert()
        .stdout(predicate::str::diff("123").trim())
        .stderr("")
        .success();
}

#[tokio::test]
async fn template() {
    let server = TestServer::new().await;

    let dir = tempdir().unwrap();
    let path = dir.path().join("template");
    let path = path.to_str().unwrap();

    // create template
    default_cmd!()
        .arg("--dry-run")
        .args(["--to", path])
        .server_with_auth(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    server
        .respond(200, TEST_DATA.join("create/creation.json"))
        .await;

    // create bug from template
    cmd!("bite bugzilla create")
        .args(["--from", path])
        .server_with_auth(&server)
        .assert()
        .stdout(predicate::str::diff("123").trim())
        .stderr("")
        .success();
}

#[tokio::test]
async fn custom_fields() {
    let server = TestServer::new().await;

    let fields = serde_json::json!({
        "fields": [
            { "id": 1, "name": "cf_str", "display_name": "Str", "is_custom": true },
            { "id": 2, "name": "cf_quoted", "display_name": "Quoted", "is_custom": true },
            { "id": 3, "name": "cf_int", "display_name": "Int", "is_custom": true },
            { "id": 4, "name": "cf_list", "display_name": "List", "is_custom": true },
            { "id": 5, "name": "cf_clear", "display_name": "Clear", "is_custom": true },
        ]
    });

    server
        .respond(200, TEST_DATA.join("create/creation.json"))
        .await;

    // unknown custom field using API name is passed through and service will return an error
    default_cmd!()
        .args(["--cf", "cf_unknown", "value"])
        .server_with_auth(&server)
        .assert()
        .stdout(predicate::str::diff("123").trim())
        .stderr("")
        .success();

    server.reset().await;
    server
        .respond_custom(
            matchers::path("/rest/field/bug"),
            wiremock::ResponseTemplate::new(200).set_body_json(&fields),
        )
        .await;

    server
        .respond_match(
            matchers::body_partial_json(serde_json::json!({
                "cf_str": "value",
                "cf_quoted": "123",
                "cf_int": 42,
                "cf_list": ["a", "b"],
                "cf_clear": "",
            })),
            200,
            TEST_DATA.join("create/creation.json"),
        )
        .await;

    // unknown custom field using humanized name is verified and converted to API name
    default_cmd!()
        .args(["--cf", "Unknown Field", "value"])
        .server_with_auth(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::diff("Error: unknown custom field: Unknown Field").trim())
        .failure()
        .code(1);

    // valid custom fields using both humanized names and IDs
    default_cmd!()
        .args(["--cf", "cf_str", "value"])
        .args(["--cf", "Str", "value"])
        .args(["--cf", "cf_quoted", "\"123\""])
        .args(["--cf", "Quoted", "\"123\""])
        .args(["--cf", "cf_int", "42"])
        .args(["--cf", "Int", "42"])
        .args(["--cf", "cf_list", r#"["a", "b"]"#])
        .args(["--cf", "List", r#"["a", "b"]"#])
        .args(["--cf", "cf_clear", "null"])
        .args(["--cf", "Clear", "null"])
        .server_with_auth(&server)
        .assert()
        .stdout(predicate::str::diff("123").trim())
        .stderr("")
        .success();
}
