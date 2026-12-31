//! Service cache support for Bugzilla.

use std::borrow::Cow;
use std::ops::Deref;
use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};

use crate::Error;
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

    /// Resolve custom field keys, translating human-readable display names to internal `cf_*` IDs.
    ///
    /// Keys already prefixed with `cf_` are passed through unchanged without querying the cache.
    /// Other keys are matched case-insensitively against cached custom field display names.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidValue`] if a display name does not match any registered custom
    /// field, or propagates any error encountered while fetching field metadata.
    pub(crate) async fn resolve_custom_fields<'a>(
        &self,
        fields: &'a IndexMap<String, serde_json::Value>,
    ) -> crate::Result<IndexMap<Cow<'a, str>, &'a serde_json::Value>> {
        let mut resolved = IndexMap::with_capacity(fields.len());
        let mut cached = None;

        for (key, value) in fields {
            let id = if key.starts_with("cf_") {
                Cow::Borrowed(key.as_str())
            } else {
                let custom_fields = match &cached {
                    Some(fields) => fields,
                    None => cached.insert(self.custom_fields().await?),
                };
                let field = custom_fields
                    .iter()
                    .find(|f| f.name.as_ref().eq_ignore_ascii_case(key))
                    .ok_or_else(|| Error::InvalidValue(format!("unknown custom field: {key}")))?;
                Cow::Owned(field.name.id.clone())
            };
            resolved.insert(id, value);
        }

        Ok(resolved)
    }
}

impl Bugzilla {
    /// Return the service cache.
    pub fn cache(&self) -> BugzillaCache<'_> {
        BugzillaCache(self)
    }
}
