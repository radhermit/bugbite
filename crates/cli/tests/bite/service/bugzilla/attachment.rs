use bugbite::test::cmd;
use predicates::prelude::*;

mod create;
mod get;
mod search;
mod update;

#[test]
fn aliases() {
    for subcmd in ["a", "attachment"] {
        for opt in ["-h", "--help"] {
            cmd!("bite bugzilla {subcmd} {opt}")
                .assert()
                .stdout(predicate::str::is_empty().not())
                .stderr("")
                .success();
        }
    }
}
