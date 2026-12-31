use std::fs;

use bugbite::test::{TestCommandExt, TestServer, cmd};
use predicates::prelude::*;
use tempfile::NamedTempFile;
use wiremock::matchers;

use crate::service::bugzilla::TEST_DATA;

#[test]
fn aliases() {
    for subcmd in ["u", "update"] {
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

    // missing IDs
    cmd!("bite bugzilla update -A test")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains(
            "required arguments were not provided",
        ))
        .failure()
        .code(2);

    // missing changes
    cmd!("bite bugzilla update 1")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::diff("Error: no parameters specified").trim())
        .failure()
        .code(1);
}

#[tokio::test]
async fn auth_required() {
    let server = TestServer::new().await;

    cmd!("bite bugzilla update 1 -A test")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::diff("Error: authentication required").trim())
        .failure();
}

#[tokio::test]
async fn no_changes() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("update/no-changes.json"))
        .await;

    // no field changes if new value is the same as the original value
    cmd!("bite bugzilla update 123 -v")
        .args(["--summary", "new summary"])
        .server_with_auth(&server)
        .assert()
        .stdout(predicate::str::diff(indoc::indoc! {"
            === Bug #1 ===
            --- Updated fields ---
            None
        "}))
        .stderr("")
        .success();

    // no field changes for comment only updates
    cmd!("bite bugzilla update 123 -v")
        .args(["--comment", "comment"])
        .server_with_auth(&server)
        .assert()
        .stdout(predicate::str::diff(indoc::indoc! {"
            === Bug #1 ===
            --- Updated fields ---
            None
            --- Added comment ---
            comment
        "}))
        .stderr("")
        .success();
}

#[tokio::test]
async fn template() {
    let server = TestServer::new().await;

    let file = NamedTempFile::new().unwrap();
    let path = file.path().to_str().unwrap();

    // create template
    cmd!("bite bugzilla update --dry-run")
        .args(["--summary", "new summary"])
        .args(["--comment-privacy", "2..=5:true"])
        .args(["--to", path])
        .server_with_auth(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    server
        .respond_match(
            matchers::path("/rest/bug/123/comment"),
            200,
            TEST_DATA.join("comment/get/single-bug.json"),
        )
        .await;
    server
        .respond_match(
            matchers::path("/rest/bug/123"),
            200,
            TEST_DATA.join("update/summary.json"),
        )
        .await;

    cmd!("bite bugzilla update 123 -v")
        .args(["--from", path])
        .server_with_auth(&server)
        .assert()
        .stdout(predicate::str::diff(indoc::indoc! {"
            === Bug #123 ===
            --- Updated fields ---
            summary: old summary -> new summary
        "}))
        .stderr("")
        .success();
}

#[tokio::test]
async fn summary() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("update/summary.json"))
        .await;

    for opt in ["-S", "--summary"] {
        cmd!("bite bugzilla update 123")
            .args([opt, "new summary"])
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();

        // verify output when running verbosely
        cmd!("bite bugzilla update 123 -v")
            .args([opt, "new summary"])
            .server_with_auth(&server)
            .assert()
            .stdout(predicate::str::diff(indoc::indoc! {"
                === Bug #123 ===
                --- Updated fields ---
                summary: old summary -> new summary
            "}))
            .stderr("")
            .success();
    }
}

#[tokio::test]
#[cfg_attr(target_os = "macos", ignore)] // requires GNU sed which isn't installed by default
async fn reply() {
    let server = TestServer::new().await;

    // editor to override interactive editor default
    let sed_editor = "sed -i -e '$a\\\n\\\nreply'";

    for opt in ["-R", "--reply"] {
        // invalid
        cmd!("bite bugzilla update 1 2 {opt}")
            .env("EDITOR", sed_editor)
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr(predicate::str::diff("Error: reply must target a single bug").trim())
            .failure()
            .code(1);

        // no comments
        server.reset().await;
        server
            .respond_match(
                matchers::path("/rest/bug/1/comment"),
                200,
                TEST_DATA.join("comment/get/nonexistent.json"),
            )
            .await;
        cmd!("bite bugzilla update 1 {opt}")
            .env("EDITOR", sed_editor)
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr(predicate::str::diff("Error: reply invalid, bug 1 has no comments").trim())
            .failure()
            .code(1);

        server.reset().await;
        server
            .respond_match(
                matchers::path("/rest/bug/1/comment"),
                200,
                TEST_DATA.join("comment/get/single-bug.json"),
            )
            .await;
        server
            .respond_match(
                matchers::path("/rest/bug/1"),
                200,
                TEST_DATA.join("update/no-changes.json"),
            )
            .await;

        // invalid comment ID
        cmd!("bite bugzilla update 1")
            .env("EDITOR", sed_editor)
            .args([opt, "7"])
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr(predicate::str::diff("Error: reply invalid, nonexistent comment #7").trim())
            .failure()
            .code(1);

        // editor returned failure
        cmd!("bite bugzilla update 1 {opt}")
            .env("EDITOR", "sed -i -e '0d'")
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr(predicate::str::contains("Error: failed editing comment"))
            .failure()
            .code(1);

        // no output by default
        cmd!("bite bugzilla update 1 {opt}")
            .env("EDITOR", sed_editor)
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();

        // last comment default
        cmd!("bite bugzilla update 1 -v {opt}")
            .env("EDITOR", sed_editor)
            .server_with_auth(&server)
            .assert()
            .stdout(predicate::str::diff(indoc::indoc! {"
                === Bug #1 ===
                --- Updated fields ---
                None
                --- Added comment ---
                (In reply to user1 from comment #6)
                > tags

                reply
            "}))
            .stderr("")
            .success();

        // no changes made
        cmd!("bite bugzilla update 1 -v {opt}")
            .env("EDITOR", "sed -i -e '100d'")
            .write_stdin("n\nY\n")
            .server_with_auth(&server)
            .assert()
            .stderr(predicate::str::contains(
                "No changes made, submit anyway? (y/N):",
            ))
            .stdout(predicate::str::diff(indoc::indoc! {"
                === Bug #1 ===
                --- Updated fields ---
                None
                --- Added comment ---
                (In reply to user1 from comment #6)
                > tags
            "}))
            .success();

        // specific comment ID
        cmd!("bite bugzilla update 1 -v")
            .env("EDITOR", sed_editor)
            .args([opt, "4"])
            .server_with_auth(&server)
            .assert()
            .stdout(predicate::str::diff(indoc::indoc! {"
                === Bug #1 ===
                --- Updated fields ---
                None
                --- Added comment ---
                (In reply to user2 from comment #4)
                > comment

                reply
            "}))
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn comment() {
    let server = TestServer::new().await;
    server
        .respond(200, TEST_DATA.join("update/no-changes.json"))
        .await;

    for opt in ["-c", "--comment"] {
        // no output by default
        cmd!("bite bugzilla update 1")
            .env("EDITOR", "tee")
            .args([opt, "comment"])
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();

        // verbose output
        cmd!("bite bugzilla update 1 -v")
            .env("EDITOR", "tee")
            .args([opt, "static"])
            .server_with_auth(&server)
            .assert()
            .stdout(predicate::str::diff(indoc::indoc! {"
                === Bug #1 ===
                --- Updated fields ---
                None
                --- Added comment ---
                static
            "}))
            .stderr("")
            .success();

        // comment from stdin
        cmd!("bite bugzilla update 1 -v")
            .env("EDITOR", "tee")
            .args([opt, "-"])
            .write_stdin("comment\n")
            .server_with_auth(&server)
            .assert()
            .stdout(predicate::str::diff(indoc::indoc! {"
                === Bug #1 ===
                --- Updated fields ---
                None
                --- Added comment ---
                comment
            "}))
            .stderr("")
            .success();

        // option used without argument spawns editor
        cmd!("bite bugzilla update 1 -v {opt}")
            .env("EDITOR", "tee")
            .write_stdin("interactive\n")
            .server_with_auth(&server)
            .assert()
            .stdout(predicate::str::diff(indoc::indoc! {"
                === Bug #1 ===
                --- Updated fields ---
                None
                --- Added comment ---
                interactive
            "}))
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn comment_from() {
    let server = TestServer::new().await;
    server
        .respond(200, TEST_DATA.join("update/no-changes.json"))
        .await;

    for opt in ["-F", "--comment-from"] {
        // missing path
        cmd!("bite bugzilla update 1 {opt}")
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr(predicate::str::contains("a value is required"))
            .failure()
            .code(2);

        // nonexistent path
        cmd!("bite bugzilla update 1")
            .args([opt, "nonexistent"])
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr(predicate::str::contains(
                "failed reading comment file: nonexistent",
            ))
            .failure()
            .code(1);

        let file = NamedTempFile::new().unwrap();
        let path = file.path().to_str().unwrap();

        // empty file
        cmd!("bite bugzilla update 1")
            .args([opt, path])
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr(predicate::str::contains("empty comment file"))
            .failure()
            .code(1);

        fs::write(path, "comment-from-file").unwrap();

        // verbose output
        cmd!("bite bugzilla update 1 -v")
            .args([opt, path])
            .server_with_auth(&server)
            .assert()
            .stdout(predicate::str::diff(indoc::indoc! {"
                === Bug #1 ===
                --- Updated fields ---
                None
                --- Added comment ---
                comment-from-file
            "}))
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn comment_privacy() {
    let server = TestServer::new().await;
    server
        .respond_match(
            matchers::path("/rest/bug/1/comment"),
            200,
            TEST_DATA.join("comment/get/single-bug.json"),
        )
        .await;
    server
        .respond_match(
            matchers::path("/rest/bug/1"),
            200,
            TEST_DATA.join("update/no-changes.json"),
        )
        .await;

    // invalid when targeting multiple bugs
    cmd!("bite bugzilla update 1 2 --comment-privacy 1")
        .server_with_auth(&server)
        .assert()
        .stdout("")
        .stderr(
            predicate::str::diff("Error: can't toggle comment privacy for multiple bugs").trim(),
        )
        .failure()
        .code(1);

    let file = NamedTempFile::new().unwrap();
    let path = file.path().to_str().unwrap();

    // various values for targeted comments and comment ranges
    for arg in ["1", "1,2", "..", "1,2:false", "2..=5:true"] {
        cmd!("bite bugzilla update 1")
            .args(["--comment-privacy", arg])
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();

        // template support
        cmd!("bite bugzilla update 1")
            .args(["--comment-privacy", arg])
            .args(["-n", "--to", path])
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();
        cmd!("bite bugzilla update 1")
            .args(["--from", path])
            .server_with_auth(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn custom_fields() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("update/no-changes.json"))
        .await;

    // unknown custom field using API name is passed through and service will return an error
    cmd!("bite bugzilla update 1")
        .args(["--cf", "cf_unknown", "value"])
        .server_with_auth(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    let fields = serde_json::json!({
        "fields": [
            { "id": 1, "name": "cf_str", "display_name": "Str", "is_custom": true },
            { "id": 2, "name": "cf_quoted", "display_name": "Quoted", "is_custom": true },
            { "id": 3, "name": "cf_int", "display_name": "Int", "is_custom": true },
            { "id": 4, "name": "cf_list", "display_name": "List", "is_custom": true },
            { "id": 5, "name": "cf_clear", "display_name": "Clear", "is_custom": true },
        ]
    });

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
            TEST_DATA.join("update/no-changes.json"),
        )
        .await;

    // unknown custom field using humanized name is verified and converted to API name
    cmd!("bite bugzilla update 1")
        .args(["--cf", "Unknown Field", "value"])
        .server_with_auth(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::diff("Error: unknown custom field: Unknown Field").trim())
        .failure()
        .code(1);

    // valid custom fields using both humanized names and IDs
    cmd!("bite bugzilla update 1")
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
        .stdout("")
        .stderr("")
        .success();
}
