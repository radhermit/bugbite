use bugbite::args as native;
use pyo3::prelude::*;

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

/// One or more strings (`str | Sequence[str]`).
pub(crate) type Strings = OneOrMany<String>;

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
