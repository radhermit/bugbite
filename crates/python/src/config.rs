use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bugbite::config as native;
use bugbite::service::ServiceKind;
use pyo3::exceptions::PyKeyError;
use pyo3::prelude::*;
use pyo3::types::{PyIterator, PyList};

use crate::args::OneOrMany;
use crate::service;

#[pyclass(mapping, module = "bugbite.config")]
pub(super) struct Config(native::Config);

impl Config {
    /// Build a service instance from a connection name and service variant.
    fn build_service(&self, name: &str, kind: ServiceKind) -> PyResult<service::Service> {
        use bugbite::service::bugzilla::Bugzilla;
        use bugbite::service::redmine::Redmine;

        let service = match kind {
            ServiceKind::Bugzilla => {
                let service = self.0.build_service::<Bugzilla>(name)?;
                service::Service::Bugzilla(service.into())
            }
            ServiceKind::Redmine => {
                let service = self.0.build_service::<Redmine>(name)?;
                service::Service::Redmine(service.into())
            }
            ServiceKind::Github => todo!(),
        };

        Ok(service)
    }
}

#[pymethods]
impl Config {
    #[new]
    #[pyo3(signature = (path = None, *, bundled=None, env=None))]
    fn new(path: Option<PathBuf>, bundled: Option<bool>, env: Option<bool>) -> PyResult<Self> {
        Ok(Self(
            native::Config::builder()
                .maybe_dir(path)
                .maybe_bundled(bundled)
                .maybe_env(env)
                .build()?,
        ))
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
        let Some(cfg) = self.0.services().get(name) else {
            return Err(PyKeyError::new_err(name.to_owned()));
        };

        self.build_service(name, cfg.kind())
    }

    /// Return a dictionary mapping connection names to instantiated services.
    fn services(&self) -> PyResult<BTreeMap<String, service::Service>> {
        self.0
            .services()
            .iter()
            .map(|(name, cfg)| Ok((name.clone(), self.build_service(name, cfg.kind())?)))
            .collect()
    }

    /// Return the configuration directory if set.
    #[getter]
    fn dir(&self) -> Option<&Path> {
        self.0.dir()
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
