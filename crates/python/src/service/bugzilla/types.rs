use std::num::ParseIntError;
use std::str::FromStr;

use bugbite::service::bugzilla as native;
use derive_more::Display;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBool;

use super::objects::{Attachment, Bug};
use crate::args::ItemId;

/// Numeric bug identifier extractor (accepts `int` or `Bug`).
#[derive(Display, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct BugId(pub u64);

impl From<BugId> for u64 {
    fn from(value: BugId) -> Self {
        value.0
    }
}

impl From<BugId> for ItemId {
    fn from(value: BugId) -> Self {
        Self::Int(value.0)
    }
}

impl FromStr for BugId {
    type Err = ParseIntError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse().map(Self)
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for BugId {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if obj.is_instance_of::<PyBool>() {
            return Err(PyTypeError::new_err("bug ID cannot be a bool"));
        }
        if let Ok(id) = obj.extract::<u64>() {
            return Ok(Self(id));
        }
        if let Ok(bug) = obj.cast::<Bug>() {
            return Ok(Self(bug.borrow().id()));
        }
        Err(PyTypeError::new_err("expected int or Bug"))
    }
}

/// Bug reference extractor accepting numeric IDs, string aliases, or `Bug` objects.
#[derive(Display, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum BugRef {
    Id(BugId),
    Alias(String),
}

impl From<BugId> for BugRef {
    fn from(value: BugId) -> Self {
        Self::Id(value)
    }
}

impl From<BugRef> for ItemId {
    fn from(value: BugRef) -> Self {
        match value {
            BugRef::Id(id) => Self::Int(id.0),
            BugRef::Alias(alias) => Self::Str(alias),
        }
    }
}

impl From<BugRef> for String {
    fn from(value: BugRef) -> Self {
        value.to_string()
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for BugRef {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(id) = obj.extract::<BugId>() {
            return Ok(Self::Id(id));
        }
        if let Ok(alias) = obj.extract::<String>() {
            if alias.is_empty() {
                return Err(PyValueError::new_err("bug alias cannot be empty"));
            }
            return Ok(Self::Alias(alias));
        }
        Err(PyTypeError::new_err("expected int, str, or Bug"))
    }
}

/// Numeric attachment identifier extractor (accepts `int` or `Attachment`).
#[derive(Display, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct AttachmentId(pub u64);

impl From<AttachmentId> for u64 {
    fn from(value: AttachmentId) -> Self {
        value.0
    }
}

impl From<AttachmentId> for ItemId {
    fn from(value: AttachmentId) -> Self {
        Self::Int(value.0)
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for AttachmentId {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if obj.is_instance_of::<PyBool>() {
            return Err(PyTypeError::new_err("attachment ID cannot be a bool"));
        }
        if let Ok(id) = obj.extract::<u64>() {
            return Ok(Self(id));
        }
        if let Ok(attachment) = obj.cast::<Attachment>() {
            return Ok(Self(attachment.borrow().id()));
        }
        Err(PyTypeError::new_err("expected int or Attachment"))
    }
}

/// Python extractor for `native::FlagChange` (parses strings like ``"review+"``).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FlagChange(native::FlagChange);

impl<'a, 'py> FromPyObject<'a, 'py> for FlagChange {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let s: String = obj.extract()?;
        let flag = s.parse()?;
        Ok(Self(flag))
    }
}

impl From<FlagChange> for native::FlagChange {
    fn from(value: FlagChange) -> Self {
        value.0
    }
}

/// Custom field value extractor for Bugzilla create and update requests.
///
/// Accepts JSON-compatible values (`str`, `int`, `Sequence[str]`, or `None`),
/// converting them into `serde_json::Value` via `pythonize`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CustomFieldValue(serde_json::Value);

impl From<CustomFieldValue> for serde_json::Value {
    fn from(val: CustomFieldValue) -> Self {
        val.0
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for CustomFieldValue {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let val = pythonize::depythonize(&obj)?;
        Ok(Self(val))
    }
}
