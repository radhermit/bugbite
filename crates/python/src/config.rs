use std::collections::BTreeMap;
use std::path::PathBuf;

use bugbite::config as native;
use pyo3::exceptions::PyKeyError;
use pyo3::prelude::*;
use pyo3::types::{PyIterator, PyList};

use crate::args::OneOrMany;
use crate::service;

#[pyclass(mapping, module = "bugbite.config")]
pub(super) struct Config(native::Config);

#[pymethods]
impl Config {
    #[new]
    #[pyo3(signature = (path = None, *, bundled=None, env=None))]
    fn new(path: Option<PathBuf>, bundled: Option<bool>, env: Option<bool>) -> PyResult<Self> {
        let mut builder = native::Config::builder();
        if let Some(value) = path {
            builder = builder.dir(value);
        }
        if let Some(value) = bundled {
            builder = builder.bundled(value);
        }
        if let Some(value) = env {
            builder = builder.env(value);
        }
        Ok(Self(builder.build()?))
    }

    #[staticmethod]
    fn from_env() -> PyResult<Self> {
        let config = native::Config::from_env()?;
        Ok(Self(config))
    }

    /// Load connections from a file or recursively from `*.toml` files in a directory.
    fn load(&mut self, paths: OneOrMany<PathBuf>) -> PyResult<()> {
        for path in paths {
            self.0.load(&path)?;
        }
        Ok(())
    }

    /// Get a service instance using a configured connection name.
    fn service(&self, name: &str) -> PyResult<service::Service> {
        let Some(config) = self.0.services().get(name) else {
            return Err(PyKeyError::new_err(name.to_owned()));
        };

        let config: service::Config = config.clone().into();
        config.try_into()
    }

    /// Return a dictionary mapping connection names to instantiated services.
    fn services(&self) -> PyResult<BTreeMap<String, service::Service>> {
        self.0
            .services()
            .iter()
            .map(|(name, cfg)| {
                let svc = service::Config::from(cfg.clone()).try_into()?;
                Ok((name.clone(), svc))
            })
            .collect()
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        let items = self
            .0
            .services()
            .iter()
            .map(|(name, cfg)| (name.clone(), service::Config::from(cfg.clone())));

        PyList::new(py, items)?.try_iter()
    }

    fn __len__(&self) -> usize {
        self.0.services().len()
    }

    fn __contains__(&self, object: &Bound<'_, PyAny>) -> bool {
        object
            .extract::<&str>()
            .is_ok_and(|name| self.0.services().contains_key(name))
    }

    fn __getitem__(&self, object: &Bound<'_, PyAny>) -> PyResult<service::Config> {
        if let Ok(name) = object.extract::<&str>()
            && let Some(service) = self.0.services().get(name)
        {
            Ok(service.clone().into())
        } else {
            Err(PyKeyError::new_err(object.clone().unbind()))
        }
    }
}

#[pymodule]
#[pyo3(name = "config")]
pub(crate) mod ext {
    use super::*;

    #[pymodule_export]
    use self::Config;

    #[pymodule_init]
    fn init(m: &Bound<'_, PyModule>) -> PyResult<()> {
        crate::register_submodule(m)
    }
}
