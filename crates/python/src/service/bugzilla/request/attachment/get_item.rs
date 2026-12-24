use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::{ItemId, OneOrMany};
use crate::service::bugzilla::objects::Attachment;

#[sync_methods(super::AttachmentClientSync)]
#[pymethods]
impl super::AttachmentClient {
    /// Retrieve attachments for one or more bugs.
    ///
    /// Args:
    ///     ids (int | str | Iterable[int | str]): Bug ID(s) or alias(es) whose attachments to retrieve.
    ///
    /// Returns:
    ///     list[list[Attachment]]: Lists of attachments corresponding to each requested bug.
    fn get_item<'py>(
        &self,
        py: Python<'py>,
        ids: OneOrMany<ItemId>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let request = self.0.attachment().get_item(ids);

        future_into_py(py, async move {
            let attachments = request.send().await?;
            Ok(attachments
                .into_iter()
                .map(|x| x.into_iter().map(Into::into).collect())
                .collect::<Vec<Vec<Attachment>>>())
        })
    }
}
