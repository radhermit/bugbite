use bugbite::test::bugzilla::get_existing_bug;
use tempfile::tempdir;

use bugbite::test::cmd;

#[tokio::test]
async fn from_bug() -> anyhow::Result<()> {
    let id = get_existing_bug().await?;

    cmd!("bite bugzilla create --from-bug {id} -S summary -D description")
        .assert()
        .success();

    Ok(())
}

#[tokio::test]
async fn from_template() -> anyhow::Result<()> {
    let id = get_existing_bug().await?;
    let dir = tempdir()?;
    let path = dir.path().join("template");
    let path = path.to_str().unwrap();

    // create template from bug
    cmd!("bite bugzilla create --from-bug {id} --to {path} --dry-run")
        .assert()
        .stdout("")
        .stderr("")
        .success();

    // use template to create bug
    cmd!("bite bugzilla create --from {path} -S summary -D description")
        .assert()
        .success();

    Ok(())
}
