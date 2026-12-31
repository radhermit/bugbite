use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::OneOrMany;
use crate::service::redmine::objects::Issue;
use crate::service::redmine::types::IssueId;
use crate::service::redmine::{Redmine, RedmineSync};

#[sync_methods(RedmineSync)]
#[pymethods]
impl Redmine {
    /// Fetch one or more issues.
    ///
    /// Args:
    ///     ids (int | Issue | Iterable[int | Issue]): Issue ID(s) or ``Issue``
    ///         instance(s) to retrieve.
    ///
    /// Keyword Args:
    ///     comments (bool, optional): Include issue comments in the response. Defaults to ``False``.
    ///
    /// Returns:
    ///     list[Issue]: Matching issue objects.
    #[pyo3(signature = (ids, *, comments=false))]
    fn get<'py>(
        &self,
        py: Python<'py>,
        ids: OneOrMany<IssueId>,
        comments: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let request = self.0.get(Vec::<u64>::from(ids)).comments(comments);

        future_into_py(py, async move {
            let issues = request.send().await?;
            Ok(issues.into_iter().map(Issue::from).collect::<Vec<_>>())
        })
    }
}
