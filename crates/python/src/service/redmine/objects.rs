use bugbite::service::redmine as native;
use bugbite_python_macros::ToDict;
use derive_more::Display;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pythonize::pythonize;

use crate::types::Timestamp;

/// Redmine issue record containing metadata, comments, and custom fields.
#[pyclass(module = "bugbite.redmine.objects", frozen, eq, str)]
#[derive(Debug, PartialEq, Eq, Display, ToDict)]
pub(crate) struct Issue(native::Issue);

#[pymethods]
impl Issue {
    /// Unique numeric identifier of the issue.
    #[getter]
    pub(crate) fn id(&self) -> u64 {
        self.0.id
    }

    /// Name or identifier of the user who created the issue.
    #[getter]
    pub(crate) fn author(&self) -> Option<&str> {
        self.0.author.as_deref()
    }

    /// Short subject or title of the issue.
    #[getter]
    pub(crate) fn subject(&self) -> Option<&str> {
        self.0.subject.as_deref()
    }

    /// Initial description text (comment 0) of the issue.
    #[getter]
    pub(crate) fn description(&self) -> Option<&str> {
        self.0.comments.first().map(|x| x.text.as_str())
    }

    /// Priority level assigned to the issue (e.g., ``"Normal"``, ``"High"``).
    #[getter]
    pub(crate) fn priority(&self) -> Option<&str> {
        self.0.priority.as_deref()
    }

    /// Current workflow status of the issue (e.g., ``"New"``, ``"Closed"``).
    #[getter]
    pub(crate) fn status(&self) -> Option<&str> {
        self.0.status.as_deref()
    }

    /// Tracker category of the issue (e.g., ``"Bug"``, ``"Feature"``).
    #[getter]
    pub(crate) fn tracker(&self) -> Option<&str> {
        self.0.tracker.as_deref()
    }

    /// Time when the issue was closed, if applicable.
    #[getter]
    pub(crate) fn closed(&self) -> Option<Timestamp> {
        self.0.closed.map(Timestamp)
    }

    /// Time when the issue was created.
    #[getter]
    pub(crate) fn created(&self) -> Option<Timestamp> {
        self.0.created.map(Timestamp)
    }

    /// Time when the issue was last modified.
    #[getter]
    pub(crate) fn updated(&self) -> Option<Timestamp> {
        self.0.updated.map(Timestamp)
    }

    /// Comments and journal entries posted on the issue.
    #[getter]
    pub(crate) fn comments(&self) -> Vec<Comment> {
        self.0.comments.iter().cloned().map(Into::into).collect()
    }

    /// Custom fields attached to the issue.
    #[getter]
    pub(crate) fn custom_fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let obj = pythonize(py, &self.0.custom_fields)?;
        Ok(obj.cast_into()?)
    }
}

impl From<native::Issue> for Issue {
    fn from(value: native::Issue) -> Self {
        Self(value)
    }
}

/// Comment or journal note posted on a Redmine issue.
#[pyclass(module = "bugbite.redmine.objects", frozen, eq, str)]
#[derive(Debug, PartialEq, Eq, Display)]
pub(crate) struct Comment(native::Comment);

#[pymethods]
impl Comment {
    /// Zero-based sequential index of the comment on the issue.
    #[getter]
    pub(crate) fn count(&self) -> u64 {
        self.0.count
    }

    /// Body text of the comment.
    #[getter]
    pub(crate) fn text(&self) -> &str {
        &self.0.text
    }

    /// Name or identifier of the user who posted the comment.
    #[getter]
    pub(crate) fn user(&self) -> String {
        self.0.user.to_string()
    }

    /// Time when the comment was created.
    #[getter]
    pub(crate) fn created(&self) -> Timestamp {
        Timestamp(self.0.created)
    }
}

impl From<native::Comment> for Comment {
    fn from(value: native::Comment) -> Self {
        Self(value)
    }
}
