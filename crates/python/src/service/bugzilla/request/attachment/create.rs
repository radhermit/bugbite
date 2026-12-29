use std::path::PathBuf;

use bugbite::service::bugzilla::attachment::create::Attachment;
use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::{ItemId, OneOrMany};
use crate::kwargs::Kwargs;

#[sync_methods(super::AttachmentClientSync)]
#[pymethods]
impl super::AttachmentClient {
    /// Retrieve attachments for one or more IDs.
    ///
    /// Args:
    ///     ids (int | str | Iterable[int | str]): Bug ID(s) or alias(es) to attach files to.
    ///     files (str | PathLike | Iterable[str | PathLike]): File path(s) to attach.
    ///
    /// Returns:
    ///     list[list[int]]: List of attachment ID lists corresponding to created attachments.
    #[pyo3(signature = (ids, files, *, **kwargs))]
    fn create<'py>(
        &self,
        py: Python<'py>,
        ids: OneOrMany<ItemId>,
        files: OneOrMany<PathBuf>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let mut kwargs = Kwargs::try_from(kwargs)?;
        let options: Attachment = kwargs.extract()?;
        kwargs.ensure_empty()?;

        let request = self
            .0
            .attachment()
            .create(ids)
            .attachments(files.into_iter().map(|file| {
                let mut attachment = options.clone();
                attachment.path = file;
                attachment
            }));

        future_into_py(py, async move {
            let attachment_ids = request.send().await?;
            Ok(attachment_ids)
        })
    }
}
