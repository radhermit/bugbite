use derive_more::Display;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;

use super::objects::Issue;
use crate::types::Int;

/// Numeric issue identifier extractor (accepts `int` or `Issue`).
#[derive(Display, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct IssueId(pub u64);

impl From<IssueId> for u64 {
    fn from(value: IssueId) -> Self {
        value.0
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for IssueId {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(Int(id)) = obj.extract::<Int<u64>>() {
            return Ok(Self(id));
        }
        if let Ok(issue) = obj.cast::<Issue>() {
            return Ok(Self(issue.borrow().id()));
        }
        Err(PyTypeError::new_err("expected int or Issue"))
    }
}
