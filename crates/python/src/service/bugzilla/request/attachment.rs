use bugbite::service::bugzilla;
use bugbite_python_macros::{sync_methods, sync_subclient};
use pyo3::prelude::*;

use crate::service::bugzilla::{Bugzilla, BugzillaSync};

mod create;
mod get;
mod get_item;
mod update;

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
