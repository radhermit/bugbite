use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::OneOrMany;
use crate::service::bugzilla::objects::Bug;
use crate::service::bugzilla::types::BugRef;
use crate::service::bugzilla::{Bugzilla, BugzillaSync};

#[sync_methods(BugzillaSync)]
#[pymethods]
impl Bugzilla {
    /// Fetch one or more bugs.
    ///
    /// Args:
    ///     ids (int | str | Bug | Iterable[int | str | Bug]): Bug ID(s), alias(es),
    ///         or ``Bug`` instance(s) to retrieve.
    ///
    /// Keyword Args:
    ///     attachments (bool, optional): Include bug attachments in the response. Defaults to ``False``.
    ///     comments (bool, optional): Include bug comments in the response. Defaults to ``False``.
    ///     history (bool, optional): Include bug change history in the response. Defaults to ``False``.
    ///
    /// Returns:
    ///     list[Bug]: Matching bug objects.
    #[pyo3(signature = (ids, *, attachments=false, comments=false, history=false))]
    fn get<'py>(
        &self,
        py: Python<'py>,
        ids: OneOrMany<BugRef>,
        attachments: bool,
        comments: bool,
        history: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let request = self
            .0
            .get(ids)
            .attachments(attachments)
            .comments(comments)
            .history(history);

        future_into_py(py, async move {
            let bugs = request.send().await?;
            Ok(bugs.into_iter().map(Bug::from).collect::<Vec<_>>())
        })
    }
}
