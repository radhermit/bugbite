use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::OneOrMany;
use crate::service::bugzilla::objects::Attachment;
use crate::service::bugzilla::types::BugRef;

#[sync_methods(super::AttachmentClientSync)]
#[pymethods]
impl super::AttachmentClient {
    /// Retrieve attachments for one or more bugs.
    ///
    /// Args:
    ///     ids (int | str | Bug | Iterable[int | str | Bug]): Bug ID(s), alias(es),
    ///         or ``Bug`` instance(s) whose attachments to retrieve.
    ///
    /// Keyword Args:
    ///     data (bool, optional): Include attachment data.
    ///     deleted (bool, optional): Include deleted attachments.
    ///     obsolete (bool, optional): Include obsolete attachments.
    ///
    /// Returns:
    ///     list[list[Attachment]]: Lists of attachments corresponding to each requested bug.
    #[pyo3(signature = (ids, *, data=true, deleted=false, obsolete=false))]
    fn get_item<'py>(
        &self,
        py: Python<'py>,
        ids: OneOrMany<BugRef>,
        data: bool,
        deleted: bool,
        obsolete: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let request = self
            .0
            .attachment()
            .get_item(ids)
            .data(data)
            .deleted(deleted)
            .obsolete(obsolete);

        future_into_py(py, async move {
            let attachments = request.send().await?;
            Ok(attachments
                .into_iter()
                .map(|x| x.into_iter().map(Into::into).collect())
                .collect::<Vec<Vec<Attachment>>>())
        })
    }
}
