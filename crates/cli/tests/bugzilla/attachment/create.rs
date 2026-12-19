use std::fs;

use bugbite::test::bugzilla::get_existing_bug;
use predicates::prelude::*;
use tempfile::NamedTempFile;

use bugbite::test::cmd;

#[tokio::test]
async fn single_attachment_to_single_bug() -> anyhow::Result<()> {
    let id = get_existing_bug().await?;

    let file = NamedTempFile::new()?;
    fs::write(&file, "test")?;
    let path = file.path().to_str().unwrap();

    cmd!("bite bugzilla attachment create {id} -v")
        .arg(path)
        .assert()
        .stdout(predicate::str::contains(format!(
            "{path}: attached to bug(s): {id}"
        )))
        .stderr("")
        .success();

    Ok(())
}
