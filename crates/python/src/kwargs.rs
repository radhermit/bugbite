use std::borrow::Cow;

use ::serde::de::DeserializeOwned;
use bugbite::template::RequestTemplate;
use indexmap::IndexMap;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::args::OneOrMany;
use crate::template::Template;

mod serde;

/// Helper for extracting typed keyword arguments from a Python `**kwargs` dict
/// while tracking unconsumed keys (such as dynamic custom fields).
#[derive(Default)]
pub(crate) struct Kwargs<'py> {
    remaining: Option<Bound<'py, PyDict>>,
}

impl<'py> Kwargs<'py> {
    /// Creates a `Kwargs` extractor from a Python `PyDict` by taking a shallow copy.
    pub(crate) fn new(dict: &Bound<'py, PyDict>) -> PyResult<Self> {
        Ok(Self {
            remaining: Some(dict.copy()?),
        })
    }

    /// Deserialize `T` from remaining keyword arguments, removing consumed fields.
    pub(crate) fn extract<T: DeserializeOwned>(&mut self) -> PyResult<T> {
        T::deserialize(serde::KwargsDeserializer::new(self)).map_err(Into::into)
    }

    /// Removes `key` from the dictionary if present and extracts it as `T`.
    ///
    /// Explicit `None` values are consumed and treated as `Ok(None)`.
    pub(crate) fn take<T>(&mut self, key: &str) -> PyResult<Option<T>>
    where
        for<'a> T: FromPyObject<'a, 'py>,
    {
        let Some(dict) = &self.remaining else {
            return Ok(None);
        };
        match dict.get_item(key)? {
            Some(val) => {
                dict.del_item(key)?;
                if val.is_none() {
                    Ok(None)
                } else {
                    Ok(Some(val.extract::<T>().map_err(Into::into)?))
                }
            }
            None => Ok(None),
        }
    }

    /// Extract all remaining keyword arguments whose names start with `prefix`.
    pub(crate) fn take_prefixed<T>(&mut self, prefix: &str) -> PyResult<Option<IndexMap<String, T>>>
    where
        for<'a> T: FromPyObject<'a, 'py>,
    {
        let Some(dict) = self.remaining.take() else {
            return Ok(None);
        };

        let py = dict.py();
        let mut matched = None;
        let mut leftover = None;

        for (k, v) in dict.iter() {
            if let Ok(key) = k.extract::<Cow<'_, str>>()
                && key.starts_with(prefix)
            {
                matched
                    .get_or_insert_with(IndexMap::new)
                    .insert(key.into_owned(), v.extract::<T>().map_err(Into::into)?);
            } else {
                leftover
                    .get_or_insert_with(|| PyDict::new(py))
                    .set_item(k, v)?;
            }
        }

        self.remaining = leftover;
        Ok(matched)
    }

    /// Extract optional ``load_template`` and ``save_template`` arguments, loading ``load_template``
    /// into ``request`` and returning any target template to save after merging kwargs.
    pub(crate) fn take_templates<T: RequestTemplate>(
        &mut self,
        request: &mut T,
    ) -> PyResult<Option<Template>> {
        if let Some(templates) = self.take::<OneOrMany<Template>>("load_template")? {
            request.load_templates(templates)?;
        }
        self.take("save_template")
    }

    /// Consumes the helper and returns any unconsumed entries as a `PyDict`,
    /// or `None` if all keys were extracted.
    pub(crate) fn into_remaining(self) -> Option<Bound<'py, PyDict>> {
        self.remaining.filter(|d| !d.is_empty())
    }

    /// Raise a Python `TypeError` if any unconsumed keyword arguments remain.
    pub(crate) fn ensure_empty(self) -> PyResult<()> {
        let Some(dict) = self.into_remaining() else {
            return Ok(());
        };

        let keys: Vec<String> = dict.keys().extract()?;
        Err(PyTypeError::new_err(format!(
            "unexpected keyword argument(s): {}",
            keys.join(", ")
        )))
    }
}

impl<'py> TryFrom<Option<&Bound<'py, PyDict>>> for Kwargs<'py> {
    type Error = PyErr;

    fn try_from(kwargs: Option<&Bound<'py, PyDict>>) -> PyResult<Self> {
        match kwargs {
            Some(dict) => Self::new(dict),
            None => Ok(Self::default()),
        }
    }
}
