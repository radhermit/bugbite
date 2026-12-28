use bugbite::service as native;
use pyo3::prelude::*;

pub(crate) mod bugzilla;
pub(crate) mod redmine;

#[derive(IntoPyObject)]
pub(crate) enum Service {
    Bugzilla(bugzilla::Bugzilla),
    Redmine(redmine::Redmine),
}

#[derive(IntoPyObject)]
pub(crate) enum Config {
    Bugzilla(bugzilla::Config),
    Redmine(redmine::Config),
}

impl From<native::Config> for Config {
    fn from(value: native::Config) -> Self {
        use native::Config::*;
        match value {
            Bugzilla(config) => Self::Bugzilla(config.into()),
            Redmine(config) => Self::Redmine(config.into()),
            Github(_) => todo!(),
        }
    }
}

/// Generate shared methods for a service class.
macro_rules! impl_service_new {
    ($async:ident, $sync:ident, $native:ty) => {
        #[sync_methods($sync)]
        #[pymethods]
        impl $async {
            /// Create a new service client.
            ///
            /// Args:
            ///     base (str): Base URL of the service instance.
            ///     name (str, optional): Connection profile name used to load stored configuration or credentials.
            ///     key (str, optional): API key or personal access token for authentication.
            ///     key_command (str, optional): Shell command whose first line of output is the API key.
            ///     user (str, optional): Login username for password-based authentication.
            ///     password (str, optional): Password for password-based authentication.
            ///     password_command (str, optional): Shell command whose first line of output is the password.
            ///     certificate (str | os.PathLike, optional): Path to an additional root CA certificate.
            ///     concurrent (int, optional): Maximum idle connections kept per host (defaults to ``3``).
            ///     insecure (bool, optional): Skip TLS certificate verification when ``True`` (defaults to ``False``).
            ///     proxy (str, optional): Proxy configuration (``"system"``, ``"none"``, or a proxy URL).
            ///     timeout (float, optional): Request timeout in seconds (defaults to ``30.0``).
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

                let service = <$native>::builder(base)?
                    .maybe_name(name)
                    .client(client)
                    .auth(auth)
                    .build()?;

                Ok(Self(service))
            }

            /// Create a new service client using credentials from environment variables.
            ///
            /// Args:
            ///     base (str): Base URL of the service instance.
            ///     name (str, optional): Connection profile name used to namespace environment variables.
            ///
            /// Returns:
            ///     Bugzilla: Configured Bugzilla service client.
            #[staticmethod]
            #[pyo3(signature = (base, *, name=None))]
            pub(crate) fn from_env(base: &str, name: Option<&str>) -> PyResult<Self> {
                Ok(Self(
                    <$native>::builder(base)?
                        .maybe_name(name)
                        .from_env()
                        .build()?,
                ))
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
    };
}
use impl_service_new;
