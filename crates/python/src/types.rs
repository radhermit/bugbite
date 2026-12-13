use std::str::FromStr;

use bugbite::objects as native;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDateTime, PyFrozenSet, PyTzInfo};

/// Wrapper to convert `jiff::Timestamp` into a Python UTC `datetime`.
pub(crate) struct Timestamp(pub(crate) jiff::Timestamp);

impl<'py> IntoPyObject<'py> for Timestamp {
    type Target = PyDateTime;
    type Output = Bound<'py, Self::Target>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        let secs = self.0.as_second() as f64;
        let micros = self.0.subsec_microsecond() as f64 / 1_000_000.0;
        let tz = PyTzInfo::utc(py)?;
        PyDateTime::from_timestamp(py, secs + micros, Some(&tz))
    }
}

/// Wrapper to convert any Rust iterable into a Python `frozenset`.
pub(crate) struct FrozenSet<I>(pub(crate) I);

impl<'py, I> IntoPyObject<'py> for FrozenSet<I>
where
    I: IntoIterator,
    I::Item: IntoPyObject<'py>,
{
    type Target = PyFrozenSet;
    type Output = Bound<'py, Self::Target>;
    type Error = PyErr;

    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        PyFrozenSet::new(py, self.0)
    }
}

/// Wrapper for `RangeOrValue` that extracts single values or ranges.
pub(crate) struct RangeOrValue<T: Eq>(native::RangeOrValue<T>);

impl<'a, 'py, T> FromPyObject<'a, 'py> for RangeOrValue<T>
where
    T: Eq,
    for<'b> T: FromPyObject<'b, 'py>,
    native::RangeOrValue<T>: FromStr,
    <native::RangeOrValue<T> as FromStr>::Err: std::fmt::Display,
{
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> Result<Self, Self::Error> {
        if let Ok(val) = ob.extract::<T>() {
            Ok(Self(native::RangeOrValue::Value(val)))
        } else if let Ok(s) = ob.extract::<String>() {
            let parsed = s
                .parse()
                .map_err(|e| PyValueError::new_err(format!("{e}")))?;
            Ok(Self(parsed))
        } else {
            Err(PyTypeError::new_err("expected an integer or range string"))
        }
    }
}

impl<T: Eq> From<RangeOrValue<T>> for native::RangeOrValue<T> {
    fn from(val: RangeOrValue<T>) -> Self {
        val.0
    }
}
