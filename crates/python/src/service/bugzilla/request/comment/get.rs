use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::OneOrMany;
use crate::service::bugzilla::objects::Comment;
use crate::types::Int;

#[sync_methods(super::CommentClientSync)]
#[pymethods]
impl super::CommentClient {
    /// Retrieve comments for one or more IDs.
    ///
    /// Args:
    ///     ids (int | Iterable[int]): ID(s) of comments to retrieve.
    ///
    /// Returns:
    ///     list[Comment]: List of comments corresponding to each requested ID.
    fn get<'py>(&self, py: Python<'py>, ids: OneOrMany<Int<u64>>) -> PyResult<Bound<'py, PyAny>> {
        let request = self.0.comment().get(Vec::<u64>::from(ids));

        future_into_py(py, async move {
            let comments = request.send().await?;
            Ok(comments
                .into_iter()
                .map(Into::into)
                .collect::<Vec<Comment>>())
        })
    }
}
