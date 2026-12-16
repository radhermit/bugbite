use bugbite::service::redmine as native;
use bugbite_python_macros::DictSerde;
use derive_more::Display;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pythonize::pythonize;

use crate::types::Timestamp;

#[pyclass(module = "bugbite.redmine", frozen, eq, str)]
#[derive(Debug, PartialEq, Eq, Display, DictSerde)]
pub(crate) struct Issue(native::Issue);

#[pymethods]
impl Issue {
    #[getter]
    fn id(&self) -> u64 {
        self.0.id
    }

    #[getter]
    fn author(&self) -> Option<&str> {
        self.0.author.as_deref()
    }

    #[getter]
    fn subject(&self) -> Option<&str> {
        self.0.subject.as_deref()
    }

    #[getter]
    fn description(&self) -> Option<&str> {
        self.0.comments.first().map(|x| x.text.as_str())
    }

    #[getter]
    fn priority(&self) -> Option<&str> {
        self.0.priority.as_deref()
    }

    #[getter]
    fn status(&self) -> Option<&str> {
        self.0.status.as_deref()
    }

    #[getter]
    fn tracker(&self) -> Option<&str> {
        self.0.tracker.as_deref()
    }

    #[getter]
    fn closed(&self) -> Option<Timestamp> {
        self.0.closed.map(Timestamp)
    }

    #[getter]
    fn created(&self) -> Option<Timestamp> {
        self.0.created.map(Timestamp)
    }

    #[getter]
    fn updated(&self) -> Option<Timestamp> {
        self.0.updated.map(Timestamp)
    }

    #[getter]
    fn comments(&self) -> Vec<Comment> {
        self.0.comments.iter().cloned().map(Into::into).collect()
    }

    #[getter]
    fn custom_fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let obj = pythonize(py, &self.0.custom_fields)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        Ok(obj.cast_into()?)
    }
}

impl From<native::Issue> for Issue {
    fn from(value: native::Issue) -> Self {
        Self(value)
    }
}

#[pyclass(module = "bugbite.redmine", frozen, eq, str)]
#[derive(Debug, PartialEq, Eq, Display)]
pub(super) struct Comment(native::Comment);

#[pymethods]
impl Comment {
    #[getter]
    fn count(&self) -> u64 {
        self.0.count
    }

    #[getter]
    fn text(&self) -> &str {
        &self.0.text
    }

    #[getter]
    fn user(&self) -> String {
        self.0.user.to_string()
    }

    #[getter]
    fn created(&self) -> Timestamp {
        Timestamp(self.0.created)
    }
}

impl From<native::Comment> for Comment {
    fn from(value: native::Comment) -> Self {
        Self(value)
    }
}
