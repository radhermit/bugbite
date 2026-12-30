use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::OneOrMany;
use crate::service::bugzilla::objects::Event;
use crate::service::bugzilla::types::BugRef;
use crate::service::bugzilla::{Bugzilla, BugzillaSync};

#[sync_methods(BugzillaSync)]
#[pymethods]
impl Bugzilla {
    /// Retrieve the history for one or more bugs.
    ///
    /// Args:
    ///     ids (int | str | Bug | Iterable[int | str | Bug]): Bug ID(s), alias(es),
    ///         or ``Bug`` instance(s) whose history to retrieve.
    ///
    /// Returns:
    ///     list[list[Event]]: Lists of events corresponding to each requested bug.
    fn history<'py>(&self, py: Python<'py>, ids: OneOrMany<BugRef>) -> PyResult<Bound<'py, PyAny>> {
        let request = self.0.history(ids);

        future_into_py(py, async move {
            let history = request.send().await?;
            Ok(history
                .into_iter()
                .map(|x| x.into_iter().map(Into::into).collect())
                .collect::<Vec<Vec<Event>>>())
        })
    }
}
