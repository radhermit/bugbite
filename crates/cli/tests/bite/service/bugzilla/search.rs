use bugbite::test::{TestCommandExt, TestServer, cmd};
use predicates::prelude::*;
use tempfile::tempdir;

use crate::service::bugzilla::TEST_DATA;

#[test]
fn aliases() {
    for subcmd in ["s", "search"] {
        for opt in ["-h", "--help"] {
            cmd!("bite bugzilla {subcmd} {opt}")
                .assert()
                .stdout(predicate::str::is_empty().not())
                .stderr("")
                .success();
        }
    }
}

#[test]
fn invalid_ids() {
    for opt in ["-i", "--id"] {
        cmd!("bite bugzilla search")
            .args([opt, "id"])
            .assert()
            .stdout("")
            .stderr(predicate::str::is_empty().not())
            .failure()
            .code(2);
    }
}

#[test]
fn multiple_stdin() {
    cmd!("bite bugzilla search --id - -")
        .write_stdin("12345\n")
        .assert()
        .stdout("")
        .stderr(predicate::str::contains(
            "stdin argument used more than once",
        ))
        .failure()
        .code(2);
}

#[tokio::test]
async fn fields() {
    let server = TestServer::new().await;

    server.respond(200, TEST_DATA.join("search/ids.json")).await;

    for opt in ["-f", "--fields"] {
        // invalid field
        cmd!("bite bugzilla search test")
            .args([opt, "field"])
            .server(&server)
            .assert()
            .stdout("")
            .stderr(predicate::str::contains("invalid filter field"))
            .failure()
            .code(2);

        // IDS only
        cmd!("bite bugzilla search test")
            .args([opt, "id"])
            .server(&server)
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

#[tokio::test]
async fn no_matches() {
    let server = TestServer::new().await;

    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    for opt in ["", "-v", "--verbose"] {
        cmd!("bite bugzilla search nonexistent {opt}")
            .server(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn template() {
    let server = TestServer::new().await;

    // output template to stdout
    cmd!("bite bugzilla search -c 1d -n")
        .args(["--to", "-"])
        .server(&server)
        .assert()
        .stdout(predicate::str::diff("created = \"1d\"").trim())
        .stderr("")
        .success();

    let dir = tempdir().unwrap();
    let path = dir.path().join("template");
    let path = path.to_str().unwrap();

    // save template to a specific path
    cmd!("bite bugzilla search -c 1d -n")
        .args(["--to", path])
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    // load template
    cmd!("bite bugzilla search")
        .args(["--from", path])
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}

#[tokio::test]
async fn browser() {
    let server = TestServer::new().await;

    for opt in ["-b", "--browser"] {
        cmd!("bite bugzilla search test {opt}")
            .server(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();
    }
}

#[tokio::test]
async fn output() {
    let server = TestServer::new().await;

    server.respond(200, TEST_DATA.join("search/ids.json")).await;

    // JSON
    cmd!("bite bugzilla search --json test")
        .server(&server)
        .assert()
        .stdout(predicate::str::diff(indoc::indoc! {r#"
            {"id":924847}
            {"id":924852}
            {"id":924854}
            {"id":924855}
            {"id":924856}
        "#}))
        .stderr("")
        .success();

    // nonexistent field
    cmd!("bite bugzilla search -f alias test")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}

#[tokio::test]
async fn custom_fields() {
    let server = TestServer::new().await;
    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    // missing args
    cmd!("bite bugzilla search --cf")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("value is required"))
        .failure()
        .code(2);

    // existing
    cmd!("bite bugzilla search --cf field")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    // single
    cmd!("bite bugzilla search --cf field=value")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    // multiple
    cmd!("bite bugzilla search --cf field1=value --cf field1='!= value'")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}

#[tokio::test]
async fn changed() {
    let server = TestServer::new().await;
    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    // missing field
    cmd!("bite bugzilla search --changed")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("value is required"))
        .failure()
        .code(2);

    // single
    cmd!("bite bugzilla search --changed alias")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    // multiple
    cmd!("bite bugzilla search --changed blocks,depends")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    // invalid time
    cmd!("bite bugzilla search --changed blocks=2")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("invalid changed value: blocks=2"))
        .failure()
        .code(2);

    // time range
    cmd!("bite bugzilla search --changed blocks=1d")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    // time static
    cmd!("bite bugzilla search --changed blocks,depends=2020-02-02")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}

#[tokio::test]
async fn changed_by() {
    let server = TestServer::new().await;
    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    // missing args
    cmd!("bite bugzilla search --changed-by")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("value is required"))
        .failure()
        .code(2);

    // missing value
    cmd!("bite bugzilla search --changed-by alias")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("missing users"))
        .failure()
        .code(2);

    // single
    cmd!("bite bugzilla search --changed-by alias=user")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    // multiple
    cmd!("bite bugzilla search --changed-by blocks,depends=user1,user2")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}

#[tokio::test]
async fn changed_from() {
    let server = TestServer::new().await;
    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    // missing args
    cmd!("bite bugzilla search --changed-from")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("value is required"))
        .failure()
        .code(2);

    // missing value
    cmd!("bite bugzilla search --changed-from alias")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("missing value"))
        .failure()
        .code(2);

    // single
    cmd!("bite bugzilla search --changed-from alias=user")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}

#[tokio::test]
async fn changed_to() {
    let server = TestServer::new().await;
    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    // missing args
    cmd!("bite bugzilla search --changed-to")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("value is required"))
        .failure()
        .code(2);

    // missing value
    cmd!("bite bugzilla search --changed-to alias")
        .server(&server)
        .assert()
        .stdout("")
        .stderr(predicate::str::contains("missing value"))
        .failure()
        .code(2);

    // single
    cmd!("bite bugzilla search --changed-to alias=user")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}

#[tokio::test]
async fn id() {
    let server = TestServer::new().await;
    server
        .respond(200, TEST_DATA.join("search/nonexistent.json"))
        .await;

    // multiple options
    cmd!("bite bugzilla search --id 1 --id 2")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    // comma separated args
    for arg in ["1,2,3", ">50,<100"] {
        cmd!("bite bugzilla search --id {arg}")
            .server(&server)
            .assert()
            .stdout("")
            .stderr("")
            .success();
    }

    // comma separated stdin args
    cmd!("bite bugzilla search --id -")
        .write_stdin("1,2,3\n")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();

    // newline separated stdin args
    cmd!("bite bugzilla search --id -")
        .write_stdin("1\n2\n3\n")
        .server(&server)
        .assert()
        .stdout("")
        .stderr("")
        .success();
}
