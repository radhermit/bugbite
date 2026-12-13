use bugbite::service as native;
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
        let service = match config {
            Config::Bugzilla(config) => Self::Bugzilla(config.try_into()?),
            Config::Redmine(config) => Self::Redmine(config.try_into()?),
        };

        Ok(service)
    }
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

#[pymodule]
#[pyo3(name = "service")]
pub(crate) mod ext {
    use super::*;

    #[pymodule_init]
    fn init(m: &Bound<'_, PyModule>) -> PyResult<()> {
        crate::register_submodule(m)
    }
}
