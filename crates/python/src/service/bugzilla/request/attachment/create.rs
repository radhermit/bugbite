use std::path::PathBuf;

use bugbite::service::bugzilla::attachment::create::Attachment;
use bugbite::traits::RequestSend;
use bugbite_python_macros::sync_methods;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::args::OneOrMany;
use crate::kwargs::Kwargs;
use crate::service::bugzilla::types::BugRef;

#[sync_methods(super::AttachmentClientSync)]
#[pymethods]
impl super::AttachmentClient {
    /// Create attachments for one or more bugs.
    ///
    /// Args:
    ///     ids (int | str | Bug | Iterable[int | str | Bug]): Bug ID(s), alias(es),
    ///         or ``Bug`` instance(s) to attach files to.
    ///     files (str | PathLike | Iterable[str | PathLike]): File or directory path(s) to attach.
    ///
    /// Keyword Args:
    ///     comment (str | None): Comment related to the attachment.
    ///     description (str | None): Attachment description, defaults to the submitted file name.
    ///     flags (list[dict] | None): Attachment flags to set on creation.
    ///     mime_type (str | None): MIME type of the attachment, auto-detected if omitted.
    ///     name (str | None): Attachment file name, defaults to the submitted file name.
    ///     is_patch (bool | None): Whether the attachment is a patch file.
    ///     is_private (bool | None): Whether to mark the attachment private on creation.
    ///     compress (str | None): Compression format to apply ("bz2", "gz", "lz", "xz", or "zstd").
    ///     auto_compress (str | int | None): Size threshold above which attachments are compressed (e.g. "1000KiB").
    ///     auto_truncate (int | None): Maximum trailing lines to keep for text attachments before compressing.
    ///
    /// Returns:
    ///     list[list[int]]: List of attachment ID lists corresponding to created attachments.
    #[pyo3(signature = (ids, files, *, **kwargs))]
    fn create<'py>(
        &self,
        py: Python<'py>,
        ids: OneOrMany<BugRef>,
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
