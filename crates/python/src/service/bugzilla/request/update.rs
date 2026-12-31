use bugbite::service::bugzilla::update as native;
use bugbite::traits::{Merge, RequestSend};
use bugbite_python_macros::{ToDict, sync_methods};
use derive_more::Display;
use indexmap::IndexMap;
use jiff::tz::TimeZone;
use pyo3::exceptions::PyKeyError;
use pyo3::prelude::*;
use pyo3::types::{PyDateTime, PyDict, PyIterator, PyList, PyTzInfo};
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::OneOrMany;
use crate::kwargs::Kwargs;
use crate::service::bugzilla::types::{BugId, BugRef, CustomFieldValue, FlagChange};
use crate::service::bugzilla::{Bugzilla, BugzillaSync};
use crate::types::SetChange;

struct Params {
    alias: Option<OneOrMany<SetChange<String>>>,
    assignee: Option<String>,
    blocks: Option<OneOrMany<SetChange<BugId>>>,
    cc: Option<OneOrMany<SetChange<String>>>,
    comment: Option<String>,
    comment_is_private: Option<bool>,
    component: Option<String>,
    depends: Option<OneOrMany<SetChange<BugId>>>,
    duplicate_of: Option<BugId>,
    flags: Option<OneOrMany<FlagChange>>,
    groups: Option<OneOrMany<SetChange<String>>>,
    keywords: Option<OneOrMany<SetChange<String>>>,
    os: Option<String>,
    platform: Option<String>,
    priority: Option<String>,
    product: Option<String>,
    qa: Option<String>,
    resolution: Option<String>,
    see_also: Option<OneOrMany<SetChange<String>>>,
    severity: Option<String>,
    status: Option<String>,
    summary: Option<String>,
    target: Option<String>,
    url: Option<String>,
    version: Option<String>,
    whiteboard: Option<String>,
    custom_fields: IndexMap<String, CustomFieldValue>,
}

impl<'py> TryFrom<Kwargs<'py>> for Params {
    type Error = PyErr;

    fn try_from(mut kw: Kwargs<'py>) -> PyResult<Self> {
        let mut custom_fields: IndexMap<String, CustomFieldValue> =
            kw.take("custom_fields")?.unwrap_or_default();
        if let Some(cf_kwargs) = kw.take_prefixed("cf_")? {
            custom_fields.extend(cf_kwargs);
        }

        let params = Self {
            alias: kw.take("alias")?,
            assignee: kw.take("assignee")?,
            blocks: kw.take("blocks")?,
            cc: kw.take("cc")?,
            comment: kw.take("comment")?,
            comment_is_private: kw.take("comment_is_private")?,
            component: kw.take("component")?,
            depends: kw.take("depends")?,
            duplicate_of: kw.take("duplicate_of")?,
            flags: kw.take("flags")?,
            groups: kw.take("groups")?,
            keywords: kw.take("keywords")?,
            os: kw.take("os")?,
            platform: kw.take("platform")?,
            priority: kw.take("priority")?,
            product: kw.take("product")?,
            qa: kw.take("qa")?,
            resolution: kw.take("resolution")?,
            see_also: kw.take("see_also")?,
            severity: kw.take("severity")?,
            status: kw.take("status")?,
            summary: kw.take("summary")?,
            target: kw.take("target")?,
            url: kw.take("url")?,
            version: kw.take("version")?,
            whiteboard: kw.take("whiteboard")?,
            custom_fields,
        };

        kw.ensure_empty()?;

        Ok(params)
    }
}

impl Merge<Params> for native::Parameters {
    fn merge(&mut self, other: Params) {
        let params = Self {
            alias: other.alias.map(Into::into),
            assignee: other.assignee,
            blocks: other.blocks.map(Into::into),
            cc: other.cc.map(Into::into),
            comment: other.comment,
            comment_is_private: other.comment_is_private,
            component: other.component,
            depends: other.depends.map(Into::into),
            duplicate_of: other.duplicate_of.map(Into::into),
            flags: other.flags.map(Into::into),
            groups: other.groups.map(Into::into),
            keywords: other.keywords.map(Into::into),
            os: other.os,
            platform: other.platform,
            priority: other.priority,
            product: other.product,
            qa: other.qa,
            resolution: other.resolution,
            see_also: other.see_also.map(Into::into),
            severity: other.severity,
            status: other.status,
            summary: other.summary,
            target: other.target,
            url: other.url,
            version: other.version,
            whiteboard: other.whiteboard,
            custom_fields: other
                .custom_fields
                .into_iter()
                .map(|(k, v)| (k, v.into()))
                .collect(),

            // TODO: currently unhandled fields
            comment_from: None,
            comment_privacy: None,
        };

        self.merge(params)
    }
}

/// Summary of changes applied to a single bug during an update request.
#[pyclass(module = "bugbite.bugzilla.objects", frozen, eq, str)]
#[derive(Debug, Clone, PartialEq, Eq, Display, ToDict)]
pub(crate) struct BugUpdate(native::BugUpdate);

#[pymethods]
impl BugUpdate {
    /// The unique numeric ID of the updated bug.
    #[getter]
    fn id(&self) -> u64 {
        self.0.id
    }

    // TODO: migrate to native PyO3 jiff support once a jiff-1 feature is added
    /// The exact time that this update was done at in UTC.
    ///
    /// If no changes occured then this is the last time the bug was updated.
    #[getter]
    fn time<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDateTime>> {
        let dt = TimeZone::UTC.to_datetime(self.0.time);
        let utc = PyTzInfo::utc(py)?;
        PyDateTime::new(
            py,
            dt.year() as i32,
            dt.month() as u8,
            dt.day() as u8,
            dt.hour() as u8,
            dt.minute() as u8,
            dt.second() as u8,
            (dt.subsec_nanosecond() / 1_000) as u32,
            Some(&utc),
        )
    }

    /// Text of the comment added during the update, if any.
    #[getter]
    fn comment(&self) -> Option<String> {
        self.0.comment.clone()
    }

    /// Mapping of modified fields to their corresponding changes.
    #[getter]
    fn changes(&self) -> IndexMap<String, BugChange> {
        self.0
            .changes
            .iter()
            .map(|(k, v)| (k.clone(), BugChange(v.clone())))
            .collect()
    }

    fn __bool__(&self) -> bool {
        self.0.comment.is_some() || !self.0.changes.is_empty()
    }

    fn __len__(&self) -> usize {
        self.0.changes.len()
    }

    fn __repr__(&self) -> String {
        format!(
            "<BugUpdate id={} changes={} comment={}>",
            self.0.id,
            self.0.changes.len(),
            self.0.comment.is_some(),
        )
    }

    fn __contains__(&self, key: &str) -> bool {
        self.0.changes.contains_key(key)
    }

    fn __getitem__(&self, key: &str) -> PyResult<BugChange> {
        self.0
            .changes
            .get(key)
            .cloned()
            .map(BugChange)
            .ok_or_else(|| PyKeyError::new_err(key.to_string()))
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        PyList::new(py, self.0.changes.keys())?.try_iter()
    }
}

impl From<native::BugUpdate> for BugUpdate {
    fn from(value: native::BugUpdate) -> Self {
        Self(value)
    }
}

/// Represents the before-and-after values for a single modified Bugzilla field.
#[pyclass(module = "bugbite.bugzilla.objects", frozen, eq, hash, str)]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Display, ToDict)]
pub(crate) struct BugChange(native::BugChange);

#[pymethods]
impl BugChange {
    /// The values added to the field.
    #[getter]
    fn added(&self) -> Vec<String> {
        self.0.added.clone()
    }

    /// The values removed from the field.
    #[getter]
    fn removed(&self) -> Vec<String> {
        self.0.removed.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "BugChange(added={:?}, removed={:?})",
            self.0.added, self.0.removed
        )
    }
}

#[sync_methods(BugzillaSync)]
#[pymethods]
impl Bugzilla {
    /// Update one or more bugs.
    ///
    /// Args:
    ///     ids (int | str | Bug | Iterable[int | str | Bug]): Bug ID(s), alias(es),
    ///         or ``Bug`` instance(s) to update.
    ///
    /// Keyword Args:
    ///     alias (str | list[str], optional): Alias change(s) for the bug.
    ///     assignee (str, optional): Login name of the user to assign the bug to.
    ///     blocks (int | Bug | list[int | Bug], optional): Bug ID(s) or ``Bug``
    ///         instance(s) that this bug blocks.
    ///     cc (str | list[str], optional): User login name(s) to update on the CC list.
    ///     comment (str, optional): Comment to add to the bug.
    ///     comment_is_private (bool, optional): Enable/disable comment privacy.
    ///     component (str, optional): Name of a valid component within the target product.
    ///     depends (int | Bug | list[int | Bug], optional): Bug ID(s) or ``Bug``
    ///         instance(s) that this bug depends on.
    ///     duplicate_of (int | Bug, optional): Bug ID or ``Bug`` instance that this bug
    ///         is a duplicate of.
    ///     flags (str | list[str], optional): Flag change(s) to apply (e.g. ``"review+"``
    ///         or ``"needinfo?"``).
    ///     groups (str | list[str], optional): Group name(s) to add or remove.
    ///     keywords (str | list[str], optional): Keyword(s) to add or remove.
    ///     os (str, optional): Operating system (e.g. ``"Linux"``, ``"All"``).
    ///     platform (str, optional): Hardware platform (e.g. ``"All"``, ``"PC"``).
    ///     priority (str, optional): Priority level (e.g. ``"Normal"``, ``"High"``).
    ///     product (str, optional): Name of the product the bug belongs to.
    ///     qa (str, optional): Login name of the QA contact for the bug.
    ///     resolution (str, optional): Resolution status (e.g. ``"FIXED"``).
    ///     see_also (str | list[str], optional): External URL(s) or bug reference(s) to update.
    ///     severity (str, optional): Severity level (e.g. ``"normal"``, ``"major"``, ``"enhancement"``).
    ///     status (str, optional): Bug status (e.g. ``"ASSIGNED"``, ``"RESOLVED"``).
    ///     summary (str, optional): Brief one-line summary of the bug.
    ///     target (str, optional): Target milestone for the bug.
    ///     url (str, optional): URL associated with the bug.
    ///     version (str, optional): Product version the bug was found in.
    ///     whiteboard (str, optional): Status whiteboard text.
    ///     load_template (str | os.PathLike | list[str | os.PathLike], optional): Load parameters from TOML template file(s).
    ///     save_template (str | os.PathLike, optional): Save request parameters to a TOML template file.
    ///     custom_fields (Mapping[str, str | int | Sequence[str] | None], optional):
    ///         Mapping of custom field names (internal ``cf_*`` IDs or case-insensitive
    ///         display names) to values.
    ///     cf_* (str | int | Sequence[str] | None, optional): Custom field values
    ///         accepting a string, integer, sequence of strings, or ``None`` to clear fields.
    ///
    /// Returns:
    ///     list[BugUpdate]: Summary of changes applied to each updated bug.
    #[pyo3(signature = (ids, *, **kwargs))]
    fn update<'py>(
        &self,
        py: Python<'py>,
        ids: OneOrMany<BugRef>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let mut kwargs = Kwargs::try_from(kwargs)?;
        let mut request = self.0.update(ids);

        // load parameters from templates
        let template = kwargs.take_templates(&mut request)?;

        // function parameters override template
        let params = Params::try_from(kwargs)?;
        request.params.merge(params);

        // save template if requested
        if let Some(template) = template {
            template.save(&request)?;
        }

        future_into_py(py, async move {
            let changes = request.send().await?;
            Ok(changes.into_iter().map(BugUpdate::from).collect::<Vec<_>>())
        })
    }
}
