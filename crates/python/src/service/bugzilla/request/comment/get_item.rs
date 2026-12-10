use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::{ItemId, Variadic};
use crate::service::bugzilla::Comment;
use crate::service::bugzilla::{Bugzilla, BugzillaSync};

#[sync_methods(BugzillaSync)]
#[pymethods]
impl Bugzilla {
    /// Retrieve comments for one or more bugs.
    ///
    /// Args:
    ///     *ids (int | str | list[int | str]): Bug ID(s) or alias(es) whose comments to retrieve.
    ///
    /// Returns:
    ///     list[list[Comment]]: Lists of comments corresponding to each requested bug.
    #[pyo3(signature = (*ids))]
    fn get_item<'py>(
        &self,
        py: Python<'py>,
        ids: Variadic<ItemId>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let request = self.0.comment().get_item(ids);

        future_into_py(py, async move {
            let comments = request.send().await?;
            Ok(comments
                .into_iter()
                .map(|x| x.into_iter().map(Into::into).collect())
                .collect::<Vec<Vec<Comment>>>())
        })
    }
}
