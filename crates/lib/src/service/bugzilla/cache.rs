//! Service cache support for Bugzilla.

use std::ops::Deref;
use std::sync::Arc;

use indexmap::IndexSet;

use crate::cache::ServiceCache;
use crate::traits::RequestSend;

use super::Bugzilla;
use super::objects::BugzillaField;

/// Service-scoped cache accessor for [`Bugzilla`].
#[derive(Debug, Clone, Copy)]
pub struct BugzillaCache<'a>(&'a Bugzilla);

impl Deref for BugzillaCache<'_> {
    type Target = ServiceCache;

    fn deref(&self) -> &Self::Target {
        &self.0.0.cache
    }
}

impl BugzillaCache<'_> {
    /// Return all registered bug fields from cache, fetching from the service if missing.
    pub async fn fields(&self) -> crate::Result<Arc<IndexSet<BugzillaField>>> {
        self.get_or_fetch("fields", || async {
            Ok(self.0.fields().send().await?.into_iter().collect())
        })
        .await
    }

    /// Synchronously return cached bug fields if already populated.
    pub(crate) fn fields_sync(&self) -> Option<Arc<IndexSet<BugzillaField>>> {
        self.get("fields").ok().flatten()
    }

    /// Return registered custom bug fields from cache, fetching from the service if missing.
    pub async fn custom_fields(&self) -> crate::Result<Arc<IndexSet<BugzillaField>>> {
        self.get_or_fetch("custom_fields", || async {
            let fields = self.fields().await?;
            Ok(fields.iter().filter(|f| f.is_custom).cloned().collect())
        })
        .await
    }
}

impl Bugzilla {
    /// Return the service cache.
    pub fn cache(&self) -> BugzillaCache<'_> {
        BugzillaCache(self)
    }
}
