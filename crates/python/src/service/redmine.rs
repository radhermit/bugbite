use bugbite::service::redmine as native;
use bugbite_python_macros::{DictSerde, ServiceConfig, sync_client, sync_methods};
use pyo3::prelude::*;

pub(crate) mod objects;
pub(crate) mod request;

/// Redmine service config.
#[pyclass(module = "bugbite.redmine", frozen, eq)]
#[derive(Clone, Debug, PartialEq, DictSerde, ServiceConfig)]
pub(crate) struct Config(native::Config);

impl From<native::Config> for Config {
    fn from(value: native::Config) -> Self {
        Self(value)
    }
}

impl TryFrom<Config> for Redmine {
    type Error = PyErr;

    fn try_from(config: Config) -> Result<Self, Self::Error> {
        Ok(Self(config.0.try_into()?))
    }
}

impl TryFrom<Config> for RedmineSync {
    type Error = PyErr;

    fn try_from(config: Config) -> Result<Self, Self::Error> {
        Ok(Self(config.0.try_into()?))
    }
}

/// Asynchronous client for interacting with a Redmine instance.
#[sync_client(RedmineSync)]
#[pyclass(module = "bugbite.redmine", frozen, eq)]
#[derive(Debug, PartialEq)]
pub(crate) struct Redmine(native::Redmine);

#[sync_methods(RedmineSync)]
#[pymethods]
impl Redmine {
    /// Create a new service client.
    #[new]
    #[pyo3(signature = (
        base,
        *,
        name=None,
        key=None,
        key_command=None,
        user=None,
        password=None,
        password_command=None,
    ))]
    pub(crate) fn new(
        base: &str,
        name: Option<&str>,
        key: Option<&str>,
        key_command: Option<&str>,
        user: Option<&str>,
        password: Option<&str>,
        password_command: Option<&str>,
    ) -> PyResult<Self> {
        let mut builder = native::Redmine::builder(base)?;

        if let Some(name) = name {
            builder = builder.name(name);
        }
        if let Some(key) = key {
            builder = builder.key(key);
        }
        if let Some(command) = key_command {
            builder = builder.key_command(command);
        }
        if let Some(user) = user {
            builder = builder.user(user);
        }
        if let Some(password) = password {
            builder = builder.password(password);
        }
        if let Some(command) = password_command {
            builder = builder.password_command(command);
        }

        let service = builder.build()?;
        Ok(Self(service))
    }

    /// Create a new service client using credentials from environment variables.
    #[staticmethod]
    #[pyo3(signature = (base, *, name=None))]
    pub(crate) fn from_env(base: &str, name: Option<&str>) -> PyResult<Self> {
        let mut builder = native::Redmine::builder(base)?;

        if let Some(name) = name {
            builder = builder.name(name);
        }

        let service = builder.from_env()?.build()?;
        Ok(Self(service))
    }

    /// Create a client from a service configuration.
    #[staticmethod]
    fn from_config(config: &Config) -> PyResult<Self> {
        config.clone().try_into()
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
}
