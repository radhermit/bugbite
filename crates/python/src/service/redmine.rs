use bugbite::service::redmine as native;
use bugbite_python_macros::{ServiceConfig, ToDict, sync_client, sync_methods};
use pyo3::prelude::*;
use pyo3::types::PyDict;

pub(crate) mod objects;
pub(crate) mod request;
pub(crate) mod types;

/// Redmine service config.
#[pyclass(module = "bugbite.redmine", frozen, eq)]
#[derive(Clone, Debug, PartialEq, ToDict, ServiceConfig)]
pub(crate) struct Config(native::Config);

impl From<native::Config> for Config {
    fn from(value: native::Config) -> Self {
        Self(value)
    }
}

/// Asynchronous client for interacting with a Redmine instance.
#[sync_client(RedmineSync)]
#[pyclass(module = "bugbite.redmine", frozen, eq)]
#[derive(Debug, PartialEq)]
pub(crate) struct Redmine(native::Redmine);

impl From<native::Redmine> for Redmine {
    fn from(service: native::Redmine) -> Self {
        Self(service)
    }
}

super::impl_service!(Redmine, RedmineSync, native::Redmine);

#[sync_methods(RedmineSync)]
#[pymethods]
impl Redmine {
    /// Return the service configuration.
    #[getter]
    fn config(&self) -> Config {
        self.0.config().clone().into()
    }
}
