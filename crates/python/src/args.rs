use std::num::ParseIntError;

use bugbite::args as native;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyBool;

/// Accepts either a single value or a sequence of values from Python.
#[derive(FromPyObject)]
pub(crate) enum OneOrMany<T> {
    /// A single value.
    Single(T),
    /// A sequence of values.
    Many(Vec<T>),
}

impl<T, U> From<OneOrMany<T>> for Vec<U>
where
    U: From<T>,
{
    fn from(value: OneOrMany<T>) -> Self {
        match value {
            OneOrMany::Single(item) => vec![item.into()],
            OneOrMany::Many(items) => items.into_iter().map(Into::into).collect(),
        }
    }
}

impl<T> IntoIterator for OneOrMany<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        Vec::from(self).into_iter()
    }
}

/// A single item identifier, either numeric (`123`) or string/alias (`"123"`).
pub(crate) enum ItemId {
    /// A numeric ID (e.g., `123`).
    Int(u64),
    /// A string ID or alias (e.g., `"123"` or `"tracker-alias"`).
    Str(String),
}

impl<'a, 'py> FromPyObject<'a, 'py> for ItemId {
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        // don't allow bool values that would otherwise get extracted as an int
        if ob.is_instance_of::<PyBool>() {
            return Err(PyTypeError::new_err("item ID cannot be a bool"));
        }

        if let Ok(id) = ob.extract::<u64>() {
            Ok(Self::Int(id))
        } else if let Ok(id) = ob.extract::<String>() {
            Ok(Self::Str(id))
        } else {
            Err(PyTypeError::new_err("item ID must be an int or str"))
        }
    }
}

impl From<ItemId> for String {
    fn from(value: ItemId) -> Self {
        match value {
            ItemId::Int(id) => id.to_string(),
            ItemId::Str(id) => id,
        }
    }
}

impl TryFrom<ItemId> for u64 {
    type Error = ParseIntError;

    fn try_from(value: ItemId) -> Result<Self, Self::Error> {
        match value {
            ItemId::Int(id) => Ok(id),
            ItemId::Str(id) => id.parse(),
        }
    }
}

impl std::fmt::Display for ItemId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Int(id) => write!(f, "{id}"),
            Self::Str(id) => f.write_str(id),
        }
    }
}

/// One or more item identifiers (`int | str | Sequence[int | str]`).
pub(crate) type ItemIds = OneOrMany<ItemId>;

/// One or more strings (`str | Sequence[str]`).
pub(crate) type Strings = OneOrMany<String>;

impl TryFrom<ItemIds> for Vec<u64> {
    type Error = ParseIntError;

    fn try_from(value: ItemIds) -> Result<Self, Self::Error> {
        value.into_iter().map(TryInto::try_into).collect()
    }
}

/// Variadic argument wrapper for `*args` parameters that flattens single values
/// and sequences into a single stream of `T`.
///
/// For example, with `#[pyo3(signature = (*ids))]`, accepts `get(123)`,
/// `get(123, 456)`, `get([123, 456])`, or `get(123, ["456", "alias"])`.
#[derive(FromPyObject)]
#[pyo3(transparent)]
pub(crate) struct Variadic<T>(Vec<OneOrMany<T>>);

impl<T> From<Variadic<T>> for Vec<T> {
    fn from(value: Variadic<T>) -> Self {
        value.into_iter().collect()
    }
}

impl<T> IntoIterator for Variadic<T> {
    type Item = T;
    type IntoIter = std::iter::Flatten<std::vec::IntoIter<OneOrMany<T>>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter().flatten()
    }
}

impl TryFrom<Variadic<ItemId>> for Vec<u64> {
    type Error = ParseIntError;

    fn try_from(value: Variadic<ItemId>) -> Result<Self, Self::Error> {
        value.into_iter().map(TryInto::try_into).collect()
    }
}

/// Wrapper for `search::ExistsOrValues` that maps Python `None` to unset field matching
/// and extracts single values or sequences into `Values`.
pub(crate) struct ExistsOrValues<T>(native::ExistsOrValues<T>);

impl<'a, 'py, T> FromPyObject<'a, 'py> for ExistsOrValues<T>
where
    for<'b> T: FromPyObject<'b, 'py>,
{
    type Error = PyErr;

    fn extract(ob: Borrowed<'a, 'py, PyAny>) -> Result<Self, Self::Error> {
        use native::ExistsOrValues::*;
        if ob.is_none() {
            Ok(Self(Exists(false)))
        } else {
            let values: OneOrMany<T> = ob.extract()?;
            Ok(Self(Values(values.into())))
        }
    }
}

impl<T, U> From<ExistsOrValues<T>> for native::ExistsOrValues<U>
where
    U: From<T>,
{
    fn from(val: ExistsOrValues<T>) -> Self {
        use native::ExistsOrValues::*;
        match val.0 {
            Exists(exists) => Exists(exists),
            Values(values) => Values(values.into_iter().map(Into::into).collect()),
        }
    }
}
