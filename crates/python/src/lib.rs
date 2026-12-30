use pyo3::prelude::*;

mod args;
mod config;
mod kwargs;
mod service;
mod stream;
mod template;
mod traits;
mod types;

/// Python library for bugbite.
#[pymodule]
#[pyo3(name = "bugbite")]
mod ext {
    use pyo3::prelude::*;

    #[pymodule_export]
    use bugbite::error::python::BugbiteError;

    /// Bugzilla service bindings.
    #[pymodule]
    mod bugzilla {
        use pyo3::prelude::*;

        #[pymodule_export]
        use crate::service::bugzilla::{Bugzilla, BugzillaSync, Config};

        /// Bugzilla data objects.
        #[pymodule]
        mod objects {
            #[pymodule_export]
            use crate::service::bugzilla::objects::{
                Attachment, Bug, Change, Comment, Event, Flag,
            };
            #[pymodule_export]
            use crate::service::bugzilla::request::attachment::update::{
                AttachmentChange, AttachmentUpdate,
            };
            #[pymodule_export]
            use crate::service::bugzilla::request::update::{BugChange, FieldChange};
        }
    }

    /// Redmine service bindings.
    #[pymodule]
    mod redmine {
        use pyo3::prelude::*;

        #[pymodule_export]
        use crate::service::redmine::{Config, Redmine, RedmineSync};

        /// Redmine data objects.
        #[pymodule]
        mod objects {
            #[pymodule_export]
            use crate::service::redmine::objects::{Comment, Issue};
        }
    }

    /// Configuration bindings.
    #[pymodule]
    mod config {
        #[pymodule_export]
        use crate::config::Config;
    }

    /// Recursively register inline PyO3 submodules in Python's `sys.modules`.
    ///
    /// PyO3 attaches inline submodules as attributes on their parent module rather than
    /// adding them to `sys.modules`. Walking the module tree here enables dotted imports
    /// at any nesting depth (e.g., `from bugbite.config import Config`).
    fn register_submodules(
        m: &Bound<'_, PyModule>,
        prefix: &str,
        sys_modules: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        for (key, value) in m.dict() {
            if let Ok(submod) = value.cast::<PyModule>() {
                let full_name = format!("{prefix}.{key}");
                sys_modules.set_item(&full_name, submod)?;
                register_submodules(submod, &full_name, sys_modules)?;
            }
        }
        Ok(())
    }

    #[pymodule_init]
    fn init(m: &Bound<'_, PyModule>) -> PyResult<()> {
        let sys_modules = m.py().import("sys")?.getattr("modules")?;
        register_submodules(m, "bugbite", &sys_modules)
    }
}
