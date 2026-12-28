use std::fmt;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyAnyMethods;
use pythonize::Depythonizer;
use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, Visitor};

use super::Kwargs;

pub(super) struct KwargsDeserializer<'a, 'py> {
    kwargs: &'a mut Kwargs<'py>,
}

impl<'a, 'py> KwargsDeserializer<'a, 'py> {
    pub(super) fn new(kwargs: &'a mut Kwargs<'py>) -> Self {
        Self { kwargs }
    }
}

#[derive(Debug)]
pub(super) struct KwargsDeError(PyErr);

impl fmt::Display for KwargsDeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for KwargsDeError {}

impl de::Error for KwargsDeError {
    fn custom<T: fmt::Display>(msg: T) -> Self {
        Self(PyValueError::new_err(msg.to_string()))
    }
}

impl From<PyErr> for KwargsDeError {
    fn from(err: PyErr) -> Self {
        Self(err)
    }
}

impl From<pythonize::PythonizeError> for KwargsDeError {
    fn from(err: pythonize::PythonizeError) -> Self {
        Self(err.into())
    }
}

impl From<KwargsDeError> for PyErr {
    fn from(err: KwargsDeError) -> Self {
        err.0
    }
}

impl<'de> Deserializer<'de> for KwargsDeserializer<'_, '_> {
    type Error = KwargsDeError;

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        let mut entries = Vec::new();
        if let Some(dict) = &self.kwargs.remaining {
            for &field in fields {
                if let Some(val) = dict.get_item(field)? {
                    dict.del_item(field)?;
                    if !val.is_none() {
                        entries.push((field, val));
                    }
                }
            }
        }

        visitor.visit_map(KwargsMapAccess {
            entries: entries.into_iter(),
            current_val: None,
        })
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map enum identifier ignored_any
    }

    fn deserialize_any<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Self::Error> {
        Err(de::Error::custom("Kwargs::extract only supports structs"))
    }
}

struct KwargsMapAccess<'py, I> {
    entries: I,
    current_val: Option<Bound<'py, PyAny>>,
}

impl<'de, 'py, I> MapAccess<'de> for KwargsMapAccess<'py, I>
where
    I: Iterator<Item = (&'static str, Bound<'py, PyAny>)>,
{
    type Error = KwargsDeError;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Self::Error> {
        match self.entries.next() {
            Some((key, val)) => {
                self.current_val = Some(val);
                seed.deserialize(de::value::StrDeserializer::new(key))
                    .map(Some)
            }
            None => Ok(None),
        }
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(
        &mut self,
        seed: V,
    ) -> Result<V::Value, Self::Error> {
        let mut val = self.current_val.take().expect("value without key");
        if val.hasattr("__fspath__")? {
            val = val.call_method0("__fspath__")?;
        }
        Ok(seed.deserialize(&mut Depythonizer::from_object(&val))?)
    }
}
