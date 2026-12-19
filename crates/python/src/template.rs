use std::path::PathBuf;

use bugbite::template as native;
use pyo3::prelude::*;

/// Wrapper extracting a request template source from a Python ``str`` or ``os.PathLike``.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Template(native::Template);

impl<'a, 'py> FromPyObject<'a, 'py> for Template {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(s) = obj.extract::<String>() {
            Ok(Self(native::Template::from(s)))
        } else {
            let path = obj.extract::<PathBuf>()?;
            Ok(Self(native::Template::Path(path)))
        }
    }
}

impl From<Template> for native::Template {
    fn from(value: Template) -> Self {
        value.0
    }
}
