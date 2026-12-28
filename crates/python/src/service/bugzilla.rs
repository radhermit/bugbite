use bugbite::service::bugzilla as native;
use bugbite_python_macros::{ServiceConfig, ToDict, sync_client, sync_methods};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::kwargs::Kwargs;

pub(crate) mod objects;
pub(crate) mod request;

/// Bugzilla service config.
#[pyclass(module = "bugbite.bugzilla", frozen, eq)]
#[derive(Clone, Debug, PartialEq, ToDict, ServiceConfig)]
pub(crate) struct Config(native::Config);

impl From<native::Config> for Config {
    fn from(value: native::Config) -> Self {
        Self(value)
    }
}

/// Asynchronous client for interacting with a Bugzilla instance.
#[sync_client(BugzillaSync)]
#[pyclass(module = "bugbite.bugzilla", frozen, eq)]
#[derive(Debug, PartialEq)]
pub(crate) struct Bugzilla(native::Bugzilla);

impl From<native::Bugzilla> for Bugzilla {
    fn from(service: native::Bugzilla) -> Self {
        Self(service)
    }
}

super::impl_service_new!(Bugzilla, BugzillaSync, native::Bugzilla);

#[sync_methods(BugzillaSync)]
#[pymethods]
impl Bugzilla {
    /// Return the service configuration.
    #[getter]
    fn config(&self) -> Config {
        self.0.config().clone().into()
    }
}
