use bugbite::service::bugzilla::attachment::update as native;
use bugbite::traits::RequestSend;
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
use crate::service::bugzilla::types::AttachmentId;
use crate::traits::PyRepr;

/// Summary of changes applied to a single bug during an update request.
#[pyclass(module = "bugbite.bugzilla.objects", frozen, eq, str)]
#[derive(Debug, Clone, PartialEq, Eq, Display, ToDict)]
pub(crate) struct AttachmentUpdate(native::AttachmentUpdate);

impl From<native::AttachmentUpdate> for AttachmentUpdate {
    fn from(value: native::AttachmentUpdate) -> Self {
        Self(value)
    }
}

#[pymethods]
impl AttachmentUpdate {
    /// The unique numeric ID of the updated attachment.
    #[getter]
    fn id(&self) -> u64 {
        self.0.id
    }

    // TODO: migrate to native PyO3 jiff support once a jiff-1 feature is added
    /// The exact time that this update was done at in UTC.
    ///
    /// If no changes occured then this is the last time the attachment was updated.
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

    /// Mapping of modified fields to their corresponding changes.
    #[getter]
    fn changes(&self) -> IndexMap<String, AttachmentChange> {
        self.0
            .changes
            .iter()
            .map(|(k, v)| (k.clone(), AttachmentChange(v.clone())))
            .collect()
    }

    fn __bool__(&self) -> bool {
        !self.0.changes.is_empty()
    }

    fn __len__(&self) -> usize {
        self.0.changes.len()
    }

    fn __repr__(&self) -> String {
        format!(
            "<AttachmentUpdate id={} changes={}>",
            self.0.id,
            self.0.changes.len(),
        )
    }

    fn __contains__(&self, key: &str) -> bool {
        self.0.changes.contains_key(key)
    }

    fn __getitem__(&self, key: &str) -> PyResult<AttachmentChange> {
        self.0
            .changes
            .get(key)
            .cloned()
            .map(AttachmentChange)
            .ok_or_else(|| PyKeyError::new_err(key.to_string()))
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        PyList::new(py, self.0.changes.keys())?.try_iter()
    }
}

/// Represents the before-and-after values for a single modified Bugzilla field.
#[pyclass(module = "bugbite.bugzilla.objects", frozen, eq, hash, str)]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Display, ToDict)]
pub(crate) struct AttachmentChange(native::AttachmentChange);

#[pymethods]
impl AttachmentChange {
    /// The values added to the field.
    #[getter]
    fn added(&self) -> Option<&str> {
        self.0.added.as_deref()
    }

    /// The values removed from the field.
    #[getter]
    fn removed(&self) -> Option<&str> {
        self.0.removed.as_deref()
    }

    fn __repr__(&self) -> String {
        format!(
            "AttachmentChange(added={}, removed={})",
            self.0.added.py_repr(),
            self.0.removed.py_repr()
        )
    }
}

#[sync_methods(super::AttachmentClientSync)]
#[pymethods]
impl super::AttachmentClient {
    /// Update one or more attachments.
    ///
    /// Args:
    ///     ids (int | Attachment | Iterable[int | Attachment]): Attachment ID(s) or
    ///         ``Attachment`` instance(s) to update.
    ///
    /// Keyword Args:
    ///     comment (str | None): Comment related to the attachment.
    ///     description (str | None): Attachment description.
    ///     flags (str | list[str] | None): Attachment flag change(s) to apply (e.g. ``"review+"``).
    ///     mime_type (str | None): MIME type of the attachment (e.g. ``"text/plain"``).
    ///     name (str | None): Attachment file name.
    ///     obsolete (bool | None): Mark the attachment as obsolete.
    ///     patch (bool | None): Mark the attachment as a patch file.
    ///     private (bool | None): Mark the attachment as private.
    ///
    /// Returns:
    ///     list[AttachmentUpdate]: Summary of changes applied to each updated attachment.
    #[pyo3(signature = (ids, *, **kwargs))]
    fn update<'py>(
        &self,
        py: Python<'py>,
        ids: OneOrMany<AttachmentId>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let mut kwargs = Kwargs::try_from(kwargs)?;
        let mut request = self.0.attachment().update(Vec::<u64>::from(ids));
        request.params = kwargs.extract()?;
        kwargs.ensure_empty()?;

        future_into_py(py, async move {
            let changes = request.send().await?;
            Ok(changes
                .into_iter()
                .map(AttachmentUpdate::from)
                .collect::<Vec<_>>())
        })
    }
}
