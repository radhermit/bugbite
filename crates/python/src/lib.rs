use pyo3::prelude::*;

mod args;
mod config;
mod kwargs;
mod service;
mod stream;
mod template;
mod types;

/// Python library for bugbite.
#[pymodule]
#[pyo3(name = "bugbite")]
mod ext {
    #[pymodule_export]
    use bugbite::error::python::BugbiteError;

    #[pymodule_export]
    use crate::service::bugzilla::ext as bugzilla;

    #[pymodule_export]
    use crate::service::redmine::ext as redmine;

    #[pymodule_export]
    use crate::config::ext as config;

    #[pymodule_export]
    use crate::service::ext as service;
}

/// Register a PyO3 submodule in Python's `sys.modules` under the `bugbite` namespace.
///
/// PyO3 attaches declarative submodules as attributes on the parent module rather than
/// adding them to `sys.modules`. Registering them here enables dotted imports in Python
/// (e.g., `from bugbite.config import Config`).
pub(crate) fn register_submodule(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let name = m.name()?;
    m.py()
        .import("sys")?
        .getattr("modules")?
        .set_item(format!("bugbite.{name}"), m)
}
