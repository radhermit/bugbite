use bugbite::service::bugzilla;
use bugbite_python_macros::{sync_methods, sync_subclient};
use pyo3::prelude::*;

use crate::service::bugzilla::{Bugzilla, BugzillaSync};

mod get;
mod get_item;

#[sync_subclient(CommentClientSync)]
#[pyclass(module = "bugbite.bugzilla", frozen)]
pub(crate) struct CommentClient(bugzilla::Bugzilla);

#[sync_methods(BugzillaSync)]
#[pymethods]
impl Bugzilla {
    #[getter]
    pub(crate) fn comment(&self) -> CommentClient {
        CommentClient(self.0.clone())
    }
}
