use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::OneOrMany;
use crate::service::bugzilla::objects::Attachment;
use crate::service::bugzilla::types::AttachmentId;

#[sync_methods(super::AttachmentClientSync)]
#[pymethods]
impl super::AttachmentClient {
    /// Retrieve one or more attachments.
    ///
    /// Args:
    ///     ids (int | Attachment | Iterable[int | Attachment]): ID(s) or ``Attachment``
    ///         instance(s) to retrieve.
    ///
    /// Keyword Args:
    ///     data (bool, optional): Include attachment data.
    ///     deleted (bool, optional): Include deleted attachments.
    ///
    /// Returns:
    ///     list[Attachment]: List of attachments corresponding to each requested ID.
    #[pyo3(signature = (ids, *, data=true, deleted=false))]
    fn get<'py>(
        &self,
        py: Python<'py>,
        ids: OneOrMany<AttachmentId>,
        data: bool,
        deleted: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let request = self
            .0
            .attachment()
            .get(Vec::<u64>::from(ids))
            .data(data)
            .deleted(deleted);

        future_into_py(py, async move {
            let attachments = request.send().await?;
            Ok(attachments
                .into_iter()
                .map(Into::into)
                .collect::<Vec<Attachment>>())
        })
    }
}
