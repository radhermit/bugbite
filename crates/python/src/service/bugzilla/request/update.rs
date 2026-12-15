use std::str::FromStr;

use bugbite::service::bugzilla::update as native;
use bugbite::traits::{Merge, RequestSend, RequestTemplate};
use bugbite_python_macros::sync_methods;
use derive_more::Display;
use indexmap::IndexMap;
use jiff::{Timestamp, tz::TimeZone};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDateTime, PyDict, PyTzInfo};
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::{ItemId, OneOrMany, Strings};
use crate::kwargs::Kwargs;
use crate::service::bugzilla::{Bugzilla, BugzillaSync};

struct Params {
    alias: Option<OneOrMany<SetChange<String>>>,
    assignee: Option<String>,
    blocks: Option<OneOrMany<SetChange<u64>>>,
    cc: Option<OneOrMany<SetChange<String>>>,
    comment: Option<String>,
    comment_is_private: Option<bool>,
    component: Option<String>,
    depends: Option<OneOrMany<SetChange<u64>>>,
    duplicate_of: Option<u64>,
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
    custom_fields: Option<IndexMap<String, String>>,
}

impl<'py> TryFrom<Kwargs<'py>> for Params {
    type Error = PyErr;

    fn try_from(mut kw: Kwargs<'py>) -> PyResult<Self> {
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
            custom_fields: kw.take_prefixed("cf_")?,
        };

        kw.ensure_empty()?;

        Ok(params)
    }
}

#[derive(Debug, Clone)]
struct SetChange<T>(native::SetChange<T>);

impl<T> From<SetChange<T>> for native::SetChange<T> {
    fn from(val: SetChange<T>) -> Self {
        val.0
    }
}

impl<'a, 'py, T> FromPyObject<'a, 'py> for SetChange<T>
where
    T: FromStr + FromPyObjectOwned<'py>,
    T::Err: std::fmt::Display,
{
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> Result<Self, Self::Error> {
        // 1. If the Python value is a string, check for '+', '-', or '=' prefixes
        if let Ok(s) = obj.extract::<String>() {
            let change = if let Some(rest) = s.strip_prefix('+') {
                let val = rest
                    .parse::<T>()
                    .map_err(|e| PyValueError::new_err(e.to_string()))?;
                native::SetChange::Add(val)
            } else if let Some(rest) = s.strip_prefix('-') {
                let val = rest
                    .parse::<T>()
                    .map_err(|e| PyValueError::new_err(e.to_string()))?;
                native::SetChange::Remove(val)
            } else if let Some(rest) = s.strip_prefix('=') {
                let val = rest
                    .parse::<T>()
                    .map_err(|e| PyValueError::new_err(e.to_string()))?;
                native::SetChange::Set(val)
            } else {
                let val = s
                    .parse::<T>()
                    .map_err(|e| PyValueError::new_err(e.to_string()))?;
                native::SetChange::Set(val)
            };
            return Ok(SetChange(change));
        }

        // 2. Otherwise (e.g. a Python `int` passed for `SetChange<u64>`), extract `T` directly as `Set`
        let val = obj.extract::<T>().map_err(Into::into)?;
        Ok(SetChange(native::SetChange::Set(val)))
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
            duplicate_of: other.duplicate_of,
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
            custom_fields: other.custom_fields,

            // TODO: currently unhandled fields
            comment_from: None,
            comment_privacy: None,
            flags: None,
        };

        self.merge(params)
    }
}

/// Summary of changes applied to a single bug during an update request.
#[pyclass(module = "bugbite.bugzilla")]
#[derive(Debug, Clone)]
pub(crate) struct BugChange {
    /// The unique numeric ID of the updated bug.
    #[pyo3(get)]
    pub id: u64,

    /// Timestamp when the bug was updated (in UTC).
    updated: Timestamp,

    /// Text of the comment added during the update, if any.
    #[pyo3(get)]
    pub comment: Option<String>,

    /// Mapping of modified field names to their corresponding `FieldChange` details.
    #[pyo3(get)]
    pub changes: IndexMap<String, FieldChange>,
}

#[pymethods]
impl BugChange {
    // TODO: migrate to native PyO3 jiff support once a jiff-1 feature is added
    /// The exact time that this update was done at, for the bug (in UTC).
    ///
    /// If no changes occured then this is the last time the bug was updated.
    #[getter]
    fn updated<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDateTime>> {
        let dt = TimeZone::UTC.to_datetime(self.updated);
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

    fn __bool__(&self) -> bool {
        self.comment.is_some() || !self.changes.is_empty()
    }

    fn __len__(&self) -> usize {
        self.changes.len()
    }
}

impl From<native::BugChange> for BugChange {
    fn from(value: native::BugChange) -> Self {
        Self {
            id: value.id,
            updated: value.updated,
            comment: value.comment,
            changes: value
                .changes
                .into_iter()
                .map(|(k, v)| (k, FieldChange(v)))
                .collect(),
        }
    }
}

/// Represents the before-and-after values for a single modified Bugzilla field.
#[pyclass(module = "bugbite.bugzilla", frozen, eq, hash, str)]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Display)]
pub(crate) struct FieldChange(native::FieldChange);

#[pymethods]
impl FieldChange {
    #[new]
    #[pyo3(signature = (added = vec![], removed = vec![]))]
    fn new(added: Vec<String>, removed: Vec<String>) -> Self {
        Self(native::FieldChange { added, removed })
    }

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
            "FieldChange(added={:?}, removed={:?})",
            self.0.added, self.0.removed
        )
    }
}

#[sync_methods(BugzillaSync)]
#[pymethods]
impl Bugzilla {
    /// Update bug(s).
    ///
    /// Args:
    ///     ids (int | str | Iterable[int | str]): Bug ID(s) or alias(es) to update.
    ///     alias (str | list[str], optional): Unique alias or sequence of aliases for the bug.
    ///     assignee (str, optional): Login name of the user to assign the bug to.
    ///     blocks (int | list[int], optional): Bug ID(s) that this bug blocks.
    ///     cc (str | list[str], optional): User login name(s) to add to the CC list.
    ///     comment (str, optional): Comment to add to the bug.
    ///     comment_is_private (bool, optional): Enable/disable comment privacy.
    ///     component (str, optional): Name of a valid component within the target product.
    ///     depends (int | list[int], optional): Bug ID(s) that this bug depends on.
    ///     duplicate_of (int, optional): Bug ID that this bug is a duplicate of.
    ///     description (str, optional): Initial detailed description (first comment) of the bug.
    ///     groups (str | list[str], optional): Group name(s) to put the bug into.
    ///     keywords (str | list[str], optional): Keyword(s) to attach to the bug.
    ///     os (str, optional): Operating system (e.g. ``"Linux"``, ``"All"``).
    ///     platform (str, optional): Hardware platform (e.g. ``"All"``, ``"PC"``).
    ///     priority (str, optional): Priority level (e.g. ``"Normal"``, ``"High"``).
    ///     product (str, optional): Name of the product the bug is being filed against.
    ///     qa (str, optional): Login name of the QA contact for the bug.
    ///     resolution (str, optional): Initial resolution if creating a closed bug (e.g. ``"FIXED"``).
    ///     see_also (str | list[str], optional): External URL(s) or bug reference(s) to link.
    ///     severity (str, optional): Severity level (e.g. ``"normal"``, ``"major"``, ``"enhancement"``).
    ///     status (str, optional): Initial bug status (defaults to the server's default status).
    ///     summary (str, optional): Brief one-line summary of the bug.
    ///     target (str, optional): Target milestone for the bug.
    ///     url (str, optional): URL associated with the bug.
    ///     version (str, optional): Product version the bug was found in.
    ///     whiteboard (str, optional): Status whiteboard text.
    ///     template (str | list[str], optional): Load parameters from TOML template file(s).
    ///     **custom_fields (Any): Additional custom fields (e.g. ``cf_foo_bar="..."``).
    ///
    /// Returns:
    ///     int: The newly created bug ID.
    #[pyo3(signature = (ids, *, **kwargs))]
    fn update<'py>(
        &self,
        py: Python<'py>,
        ids: OneOrMany<ItemId>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let mut kwargs = Kwargs::try_from(kwargs)?;
        let template: Option<Strings> = kwargs.take("template")?;
        let params = Params::try_from(kwargs)?;

        let mut request = self.0.update(ids);

        // merge attributes from templates
        if let Some(values) = template {
            for value in values {
                request.load_template(&value)?;
            }
        }

        // function parameters override template
        request.params.merge(params);

        future_into_py(py, async move {
            let changes = request.send().await?;
            Ok(changes.into_iter().map(BugChange::from).collect::<Vec<_>>())
        })
    }
}
