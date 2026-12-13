use bugbite::service;
use pyo3::prelude::*;

pub(crate) mod bugzilla;
pub(crate) mod redmine;

#[derive(IntoPyObject)]
pub(crate) enum Service {
    Bugzilla(bugzilla::Bugzilla),
    Redmine(redmine::Redmine),
}

impl TryFrom<Config> for Service {
    type Error = PyErr;

    fn try_from(config: Config) -> Result<Self, Self::Error> {
        use service::ServiceKind::*;
        let url = config.base_url();
        let name = None;

        match config.kind() {
            Bugzilla => bugzilla::Bugzilla::from_env(url, name).map(Self::Bugzilla),
            Github => todo!(),
            Redmine => redmine::Redmine::from_env(url, name).map(Self::Redmine),
        }
    }
}

#[pyclass(module = "bugbite.service", frozen, eq)]
#[derive(Debug, PartialEq)]
pub(super) struct Config(service::Config);

impl From<service::Config> for Config {
    fn from(value: service::Config) -> Self {
        Self(value)
    }
}

#[pymethods]
impl Config {
    #[getter]
    fn base_url(&self) -> &str {
        self.0.base_url().as_str()
    }

    #[getter]
    fn kind(&self) -> service::ServiceKind {
        self.0.kind()
    }
}

#[pymodule]
#[pyo3(name = "service")]
pub(crate) mod ext {
    use super::*;

    #[pymodule_export]
    use self::Config;

    #[pymodule_init]
    fn init(m: &Bound<'_, PyModule>) -> PyResult<()> {
        crate::register_submodule(m)
    }
}
