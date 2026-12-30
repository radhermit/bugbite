use bugbite::service::bugzilla;
use bugbite_python_macros::{sync_methods, sync_subclient};
use pyo3::prelude::*;

use crate::service::bugzilla::{Bugzilla, BugzillaSync};

pub(crate) mod create;
pub(crate) mod get;
pub(crate) mod get_item;
pub(crate) mod update;

#[sync_subclient(AttachmentClientSync)]
#[pyclass(module = "bugbite.bugzilla", frozen)]
pub(crate) struct AttachmentClient(bugzilla::Bugzilla);

#[sync_methods(BugzillaSync)]
#[pymethods]
impl Bugzilla {
    #[getter]
    pub(crate) fn attachment(&self) -> AttachmentClient {
        AttachmentClient(self.0.clone())
    }
}
