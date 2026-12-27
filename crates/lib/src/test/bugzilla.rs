use std::sync::LazyLock;

use tokio::sync::OnceCell;

use crate::config::FromConfig;
use crate::service::bugzilla::Bugzilla;
use crate::traits::RequestSend;

pub static SERVICE: LazyLock<Bugzilla> = LazyLock::new(|| {
    let config = &*super::TEST_CONFIG;
    Bugzilla::config_builder(config, "bugzilla-test")
        .unwrap()
        .build()
        .unwrap()
});

/// ID of an existing bug.
static EXISTING_ID: OnceCell<u64> = OnceCell::const_new();

/// Create a bug.
pub async fn create_bug(summary: &str) -> crate::Result<u64> {
    SERVICE
        .create()
        .summary(summary)
        .component("TestComponent")
        .product("TestProduct")
        .description("description")
        .send()
        .await
}

/// Return an existing bug ID.
pub async fn get_existing_bug() -> crate::Result<u64> {
    EXISTING_ID
        .get_or_try_init(|| async { create_bug("existing-bug").await })
        .await
        .copied()
}
