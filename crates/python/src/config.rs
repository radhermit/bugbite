use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bugbite::config as native;
use bugbite::service::ServiceKind;
use pyo3::exceptions::PyKeyError;
use pyo3::prelude::*;

use crate::args::OneOrMany;
use crate::service;

#[pyclass(module = "bugbite.config")]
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

    /// Return the default connection name if set.
    #[getter]
    fn connection(&self) -> Option<&str> {
        self.0.connection.as_deref()
    }

    /// Get a service instance using a configured connection name, or the default connection.
    #[pyo3(signature = (name=None))]
    fn service(&self, name: Option<&str>) -> PyResult<service::Service> {
        let name = name.or(self.0.connection.as_deref()).ok_or_else(|| {
            PyKeyError::new_err("no connection specified and no default connection set")
        })?;

        let Some(cfg) = self.0.services().get(name) else {
            return Err(PyKeyError::new_err(name.to_owned()));
        };

        self.build_service(name, cfg.kind())
    }

    /// Return a dictionary mapping connection names to their configurations.
    #[getter]
    fn services(&self) -> BTreeMap<String, service::Config> {
        self.0
            .services()
            .iter()
            .map(|(name, cfg)| (name.clone(), cfg.clone().into()))
            .collect()
    }

    /// Return the configuration directory if set.
    #[getter]
    fn dir(&self) -> Option<&Path> {
        self.0.dir()
    }
}
