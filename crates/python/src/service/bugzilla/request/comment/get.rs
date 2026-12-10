use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::Variadic;
use crate::service::bugzilla::Comment;

#[sync_methods(super::CommentClientSync)]
#[pymethods]
impl super::CommentClient {
    /// Retrieve comments for one or more IDs.
    ///
    /// Args:
    ///     *ids (int | list[int]): ID(s) of comment(s) to retrieve.
    ///
    /// Returns:
    ///     list[Comment]: List of comments corresponding to each requested ID.
    #[pyo3(signature = (*ids))]
    fn get<'py>(&self, py: Python<'py>, ids: Variadic<u64>) -> PyResult<Bound<'py, PyAny>> {
        let request = self.0.comment().get(ids);

        future_into_py(py, async move {
            let comments = request.send().await?;
            Ok(comments
                .into_iter()
                .map(Into::into)
                .collect::<Vec<Comment>>())
        })
    }
}
