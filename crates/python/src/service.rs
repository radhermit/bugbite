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
