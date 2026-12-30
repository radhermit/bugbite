use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::OneOrMany;
use crate::kwargs::Kwargs;

#[sync_methods(super::AttachmentClientSync)]
#[pymethods]
impl super::AttachmentClient {
    /// Update attachments.
    ///
    /// Args:
    ///     ids (int | Iterable[int]): Attachment ID(s) to update.
    ///
    /// Keyword Args:
    ///     comment (str | None): Comment related to the attachment.
    ///     description (str | None): Attachment description.
    ///     flags (list[FlagChange] | None): Attachment flags to add, update, or remove.
    ///     mime_type (str | None): MIME type of the attachment (e.g. ``"text/plain"``).
    ///     name (str | None): Attachment file name.
    ///     obsolete (bool | None): Mark the attachment as obsolete.
    ///     patch (bool | None): Mark the attachment as a patch file.
    ///     private (bool | None): Mark the attachment as private.
    ///
    /// Returns:
    ///     list[int]: List of attachment IDs that were updated.
    #[pyo3(signature = (ids, *, **kwargs))]
    fn update<'py>(
        &self,
        py: Python<'py>,
        ids: OneOrMany<u64>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let mut kwargs = Kwargs::try_from(kwargs)?;
        let mut request = self.0.attachment().update(ids);
        request.params = kwargs.extract()?;
        kwargs.ensure_empty()?;

        future_into_py(py, async move {
            let attachment_ids = request.send().await?;
            Ok(attachment_ids)
        })
    }
}
