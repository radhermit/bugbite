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

#[sync_methods(BugzillaSync)]
#[pymethods]
impl Bugzilla {
    /// Create a new Bugzilla client.
    ///
    /// Args:
    ///     base (str): Base URL of the Bugzilla instance (e.g., ``"https://example.com"``).
    ///     name (str, optional): Connection profile name used to load stored configuration or credentials.
    ///     key (str, optional): Bugzilla API key for authentication.
    ///     key_command (str, optional): Shell command whose first line of output is the API key.
    ///     user (str, optional): Bugzilla login username for password-based authentication.
    ///     password (str, optional): Bugzilla password for password-based authentication.
    ///     password_command (str, optional): Shell command whose first line of output is the password.
    #[new]
    #[pyo3(signature = (base, *, name=None, **kwargs))]
    pub(crate) fn new(
        base: &str,
        name: Option<&str>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<Self> {
        let mut kwargs = Kwargs::try_from(kwargs)?;
        let client = kwargs.extract()?;
        let auth = kwargs.extract()?;
        kwargs.ensure_empty()?;

        let service = native::Bugzilla::builder(base)?
            .maybe_name(name)
            .client(client)
            .auth(auth)
            .build()?;

        Ok(Self(service))
    }

    /// Create a new Bugzilla client using credentials from environment variables.
    ///
    /// Args:
    ///     base (str): Base URL of the Bugzilla instance (e.g., ``"https://example.com"``).
    ///     name (str, optional): Connection profile name used to namespace environment variables.
    ///
    /// Returns:
    ///     Bugzilla: Configured Bugzilla service client.
    #[staticmethod]
    #[pyo3(signature = (base, *, name=None))]
    pub(crate) fn from_env(base: &str, name: Option<&str>) -> PyResult<Self> {
        Ok(Self(
            native::Bugzilla::builder(base)?
                .maybe_name(name)
                .from_env()
                .build()?,
        ))
    }

    /// Return the service configuration.
    #[getter]
    fn config(&self) -> Config {
        self.0.config().clone().into()
    }

    /// Return the configured service name, if set.
    #[getter]
    fn name(&self) -> Option<&str> {
        self.0.name()
    }

    /// Return true if the service has locally configured authentication credentials.
    #[getter]
    fn is_authenticated(&self) -> bool {
        self.0.is_authenticated()
    }
}
