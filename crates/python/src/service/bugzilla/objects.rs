use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use bugbite::service::bugzilla as native;
use bugbite_python_macros::ToDict;
use bytes::Bytes;
use derive_more::Display;
use indexmap::IndexSet;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyString};
use pythonize::pythonize;

use crate::types::{FrozenSet, Timestamp};

#[pyclass(module = "bugbite.bugzilla.objects", frozen, eq, hash, str)]
#[derive(Debug, PartialEq, Eq, Hash, Display, ToDict)]
#[display("{}: {} ({})", _0.id, _0.file_name, _0.summary)]
pub(crate) struct Attachment(native::Attachment);

#[pymethods]
impl Attachment {
    /// Unique numeric identifier of the attachment.
    #[getter]
    pub(crate) fn id(&self) -> u64 {
        self.0.id
    }

    /// ID of the bug this attachment belongs to.
    #[getter]
    pub(crate) fn bug_id(&self) -> u64 {
        self.0.bug_id
    }

    /// Name of the attached file.
    #[getter]
    pub(crate) fn file_name(&self) -> &str {
        &self.0.file_name
    }

    /// Short description or summary of the attachment.
    #[getter]
    pub(crate) fn summary(&self) -> &str {
        &self.0.summary
    }

    /// Size of the attachment data in bytes.
    #[getter]
    pub(crate) fn size(&self) -> u64 {
        self.0.size.as_u64()
    }

    /// Login identifier of the user who uploaded the attachment.
    #[getter]
    pub(crate) fn creator(&self) -> &str {
        &self.0.creator
    }

    /// MIME content type of the attachment (e.g., ``"text/plain"``).
    #[getter]
    pub(crate) fn content_type(&self) -> &str {
        &self.0.content_type
    }

    /// Whether the attachment is restricted to private visibility.
    #[getter]
    pub(crate) fn is_private(&self) -> bool {
        self.0.is_private
    }

    /// Whether the attachment has been marked as obsolete.
    #[getter]
    pub(crate) fn is_obsolete(&self) -> bool {
        self.0.is_obsolete
    }

    /// Whether the attachment is a patch file.
    #[getter]
    pub(crate) fn is_patch(&self) -> bool {
        self.0.is_patch
    }

    /// Time when the attachment was created.
    #[getter]
    pub(crate) fn created(&self) -> Timestamp {
        Timestamp(self.0.created)
    }

    /// Time when the attachment was last modified.
    #[getter]
    pub(crate) fn updated(&self) -> Timestamp {
        Timestamp(self.0.updated)
    }

    /// Flags set on the attachment.
    #[getter]
    pub(crate) fn flags(&self) -> Vec<Flag> {
        self.0.flags.iter().cloned().map(Into::into).collect()
    }

    /// Raw attachment payload (`bytes`).
    #[getter]
    pub(crate) fn data(&self) -> Bytes {
        self.0.data.clone()
    }

    /// Return `True` if the attachment has no data loaded.
    #[getter]
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Return `True` if the attachment has been deleted.
    #[getter]
    pub(crate) fn is_deleted(&self) -> bool {
        self.0.is_deleted()
    }

    /// Open attachment data as an in-memory file object.
    ///
    /// Args:
    ///     mode (str, optional): File mode, either ``"rb"`` (binary) or ``"r"`` / ``"rt"``
    ///         (text). Defaults to ``"rb"``.
    ///     encoding (str | None, optional): Text encoding used when ``mode`` is text.
    ///         Defaults to ``"utf-8"`` in text mode; must be None in binary mode.
    ///     errors (str | None, optional): Error handling scheme used when ``mode`` is
    ///         text. Defaults to ``"strict"`` in text mode; must be None in binary mode.
    ///
    /// Returns:
    ///     io.BytesIO | io.TextIOWrapper: A readable, seekable stream over the data.
    ///
    /// Raises:
    ///     ValueError: If the attachment has no data, ``mode`` is invalid, or
    ///         ``encoding``/``errors`` are passed in binary mode.
    #[pyo3(signature = (mode="rb", encoding=None, errors=None))]
    pub(crate) fn open<'py>(
        &self,
        py: Python<'py>,
        mode: &str,
        encoding: Option<&str>,
        errors: Option<&str>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if self.0.data.is_empty() {
            return Err(PyValueError::new_err("attachment has no data"));
        }

        let io = py.import("io")?;
        let bytes_io = io.call_method1("BytesIO", (PyBytes::new(py, &self.0.data),))?;

        match mode {
            "rb" => {
                if encoding.is_some() || errors.is_some() {
                    return Err(PyValueError::new_err(
                        "binary mode doesn't take an encoding or errors argument",
                    ));
                }
                Ok(bytes_io)
            }
            "r" | "rt" => {
                let enc = encoding.unwrap_or("utf-8");
                let err = errors.unwrap_or("strict");
                io.call_method1("TextIOWrapper", (bytes_io, enc, err))
            }
            _ => Err(PyValueError::new_err(format!("invalid mode: {mode:?}"))),
        }
    }

    /// Decode attachment data as text.
    ///
    /// Args:
    ///     encoding (str | None, optional): Text encoding to use. Defaults to ``"utf-8"``.
    ///     errors (str | None, optional): Error handling scheme (e.g., ``"strict"``,
    ///         ``"ignore"``, ``"replace"``). Defaults to ``"strict"``.
    ///
    /// Returns:
    ///     str: Decoded text content.
    ///
    /// Raises:
    ///     ValueError: If the attachment has no data to decode.
    ///     UnicodeDecodeError: If decoding fails under the given ``encoding`` and ``errors``.
    ///     LookupError: If ``encoding`` or ``errors`` is unknown.
    #[pyo3(signature = (encoding=None, errors=None))]
    pub(crate) fn text<'py>(
        &self,
        py: Python<'py>,
        encoding: Option<&str>,
        errors: Option<&str>,
    ) -> PyResult<Bound<'py, PyString>> {
        self.open(py, "r", encoding, errors)?
            .call_method0("read")?
            .cast_into()
            .map_err(Into::into)
    }

    /// Save attachment data to a file.
    ///
    /// Args:
    ///     path (str | os.PathLike | None, optional): Destination file path or existing
    ///         directory. Defaults to ``file_name`` in the current working directory.
    ///     overwrite (bool, optional): Overwrite the destination file if it already
    ///         exists. Defaults to True.
    ///
    /// Returns:
    ///     pathlib.Path: Path to the written file.
    ///
    /// Raises:
    ///     ValueError: If the attachment has no data or its filename is invalid.
    ///     FileExistsError: If ``overwrite`` is False and the destination file exists.
    ///     OSError: If writing the file to disk fails.
    #[pyo3(signature = (path=None, *, overwrite=true))]
    pub(crate) fn save(
        &self,
        py: Python<'_>,
        path: Option<PathBuf>,
        overwrite: bool,
    ) -> PyResult<PathBuf> {
        if self.0.data.is_empty() {
            return Err(PyValueError::new_err("attachment has no data to save"));
        }

        // determine default file name
        let safe_name = || {
            Path::new(&self.0.file_name).file_name().ok_or_else(|| {
                PyValueError::new_err(format!("invalid filename: {}", self.0.file_name))
            })
        };

        // determine file path
        let dest = match path {
            Some(p) if p.is_dir() => p.join(safe_name()?),
            Some(p) => p,
            None => PathBuf::from(safe_name()?),
        };

        // release the GIL while performing blocking disk I/O
        py.detach(|| {
            if overwrite {
                fs::write(&dest, &self.0.data)
            } else {
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&dest)?;
                file.write_all(&self.0.data)
            }
        })?;

        Ok(dest)
    }

    fn __bytes__(&self) -> Bytes {
        self.0.data.clone()
    }

    fn __len__(&self) -> usize {
        self.0.data.len()
    }

    fn __repr__(slf: &Bound<'_, Self>) -> String {
        let inner = &slf.borrow().0;
        let ptr = slf.as_ptr();
        format!(
            "<Attachment {} {:?} at {:p}>",
            inner.id, inner.file_name, ptr
        )
    }
}

impl From<native::Attachment> for Attachment {
    fn from(value: native::Attachment) -> Self {
        Self(value)
    }
}

#[pyclass(module = "bugbite.bugzilla.objects", frozen, eq, str)]
#[derive(Debug, PartialEq, Eq, Display, ToDict)]
pub(crate) struct Bug(native::Bug);

#[pymethods]
impl Bug {
    /// Unique numeric identifier of the bug.
    #[getter]
    pub(crate) fn id(&self) -> u64 {
        self.0.id
    }

    /// Unique string aliases assigned to the bug.
    #[getter]
    pub(crate) fn alias(&self) -> FrozenSet<&IndexSet<String>> {
        FrozenSet(&self.0.alias)
    }

    /// Login identifier of the user the bug is assigned to.
    #[getter]
    pub(crate) fn assigned_to(&self) -> Option<&str> {
        self.0.assigned_to.as_deref()
    }

    /// Time when the bug was created.
    #[getter]
    pub(crate) fn created(&self) -> Option<Timestamp> {
        self.0.created.map(Timestamp)
    }

    /// Time when the bug was last modified.
    #[getter]
    pub(crate) fn updated(&self) -> Option<Timestamp> {
        self.0.updated.map(Timestamp)
    }

    /// Login identifier of the user who reported the bug.
    #[getter]
    pub(crate) fn creator(&self) -> Option<&str> {
        self.0.creator.as_deref()
    }

    /// Short summary or title of the bug.
    #[getter]
    pub(crate) fn summary(&self) -> Option<&str> {
        self.0.summary.as_deref()
    }

    /// Current workflow status of the bug (e.g., ``"NEW"``, ``"RESOLVED"``).
    #[getter]
    pub(crate) fn status(&self) -> Option<&str> {
        self.0.status.as_deref()
    }

    /// Resolution state if the bug is closed (e.g., ``"FIXED"``, ``"DUPLICATE"``).
    #[getter]
    pub(crate) fn resolution(&self) -> Option<&str> {
        self.0.resolution.as_deref()
    }

    /// Free-form status whiteboard text.
    #[getter]
    pub(crate) fn whiteboard(&self) -> Option<&str> {
        self.0.whiteboard.as_deref()
    }

    /// Name of the product the bug is filed against.
    #[getter]
    pub(crate) fn product(&self) -> Option<&str> {
        self.0.product.as_deref()
    }

    /// Name of the product component the bug is filed against.
    #[getter]
    pub(crate) fn component(&self) -> Option<&str> {
        self.0.component.as_deref()
    }

    /// Product version associated with the bug.
    #[getter]
    pub(crate) fn version(&self) -> Option<&str> {
        self.0.version.as_deref()
    }

    /// Hardware platform the bug was reported on (e.g., ``"x86_64"``, ``"All"``).
    #[getter]
    pub(crate) fn platform(&self) -> Option<&str> {
        self.0.platform.as_deref()
    }

    /// Operating system the bug was reported on (e.g., ``"Linux"``, ``"Windows"``).
    #[getter]
    pub(crate) fn op_sys(&self) -> Option<&str> {
        self.0.op_sys.as_deref()
    }

    /// Target milestone scheduled for resolving the bug.
    #[getter]
    pub(crate) fn target(&self) -> Option<&str> {
        self.0.target.as_deref()
    }

    /// Priority level assigned to the bug (e.g., ``"P1"``, ``"High"``).
    #[getter]
    pub(crate) fn priority(&self) -> Option<&str> {
        self.0.priority.as_deref()
    }

    /// Login identifier of the QA contact for the bug.
    #[getter]
    pub(crate) fn qa_contact(&self) -> Option<&str> {
        self.0.qa_contact.as_deref()
    }

    /// Severity level of the bug (e.g., ``"normal"``, ``"critical"``).
    #[getter]
    pub(crate) fn severity(&self) -> Option<&str> {
        self.0.severity.as_deref()
    }

    /// Security or access control groups restricting visibility of the bug.
    #[getter]
    pub(crate) fn groups(&self) -> FrozenSet<&IndexSet<String>> {
        FrozenSet(&self.0.groups)
    }

    /// Bugzilla keywords attached to the bug.
    #[getter]
    pub(crate) fn keywords(&self) -> FrozenSet<&IndexSet<String>> {
        FrozenSet(&self.0.keywords)
    }

    /// Login identifiers of users on the CC list.
    #[getter]
    pub(crate) fn cc(&self) -> FrozenSet<&IndexSet<String>> {
        FrozenSet(&self.0.cc)
    }

    /// Personal or shared tags applied to the bug.
    #[getter]
    pub(crate) fn tags(&self) -> FrozenSet<&IndexSet<String>> {
        FrozenSet(&self.0.tags)
    }

    /// External URLs or cross-tracker references linked to the bug.
    #[getter]
    pub(crate) fn see_also(&self) -> FrozenSet<&IndexSet<String>> {
        FrozenSet(&self.0.see_also)
    }

    /// URL associated with the bug.
    #[getter]
    pub(crate) fn url(&self) -> Option<&str> {
        self.0.url.as_deref()
    }

    /// ID of the bug this bug is marked as a duplicate of.
    #[getter]
    pub(crate) fn duplicate_of(&self) -> Option<u64> {
        self.0.duplicate_of
    }

    /// Flags set on the bug.
    #[getter]
    pub(crate) fn flags(&self) -> Vec<Flag> {
        self.0.flags.iter().cloned().map(Into::into).collect()
    }

    /// IDs of bugs that this bug blocks.
    #[getter]
    pub(crate) fn blocks(&self) -> FrozenSet<&IndexSet<u64>> {
        FrozenSet(&self.0.blocks)
    }

    /// IDs of bugs that this bug depends on.
    #[getter]
    pub(crate) fn depends_on(&self) -> FrozenSet<&IndexSet<u64>> {
        FrozenSet(&self.0.depends_on)
    }

    /// Initial description text (comment 0) of the bug.
    #[getter]
    pub(crate) fn description(&self) -> Option<&str> {
        self.0.description()
    }

    /// Attachments uploaded to the bug.
    #[getter]
    pub(crate) fn attachments(&self) -> Vec<Attachment> {
        self.0.attachments.iter().cloned().map(Into::into).collect()
    }

    /// Comments posted on the bug.
    #[getter]
    pub(crate) fn comments(&self) -> Vec<Comment> {
        self.0.comments.iter().cloned().map(Into::into).collect()
    }

    /// Audit log of historical changes made to the bug.
    #[getter]
    pub(crate) fn history(&self) -> Vec<Event> {
        self.0.history.clone().into_iter().map(Into::into).collect()
    }

    /// Custom fields (``cf_*``) attached to the bug.
    #[getter]
    pub(crate) fn custom_fields<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let obj = pythonize(py, &self.0.custom_fields)?;
        Ok(obj.cast_into()?)
    }

    fn __repr__(slf: &Bound<'_, Self>) -> String {
        format!("<Bug {} at {:p}>", slf.borrow().0.id, slf.as_ptr())
    }
}

impl From<native::Bug> for Bug {
    fn from(value: native::Bug) -> Self {
        Self(value)
    }
}

#[pyclass(module = "bugbite.bugzilla.objects", frozen, eq, str)]
#[derive(Debug, PartialEq, Eq, Display, ToDict)]
pub(crate) struct Comment(native::Comment);

#[pymethods]
impl Comment {
    /// Unique numeric identifier of the comment.
    #[getter]
    pub(crate) fn id(&self) -> u64 {
        self.0.id
    }

    /// ID of the bug this comment belongs to.
    #[getter]
    pub(crate) fn bug_id(&self) -> u64 {
        self.0.bug_id
    }

    /// ID of the attachment associated with this comment, if any.
    #[getter]
    pub(crate) fn attachment_id(&self) -> Option<u64> {
        self.0.attachment_id
    }

    /// Zero-based sequential index of the comment on the bug.
    #[getter]
    pub(crate) fn count(&self) -> usize {
        self.0.count
    }

    /// Body text of the comment.
    #[getter]
    pub(crate) fn text(&self) -> &str {
        &self.0.text
    }

    /// Login identifier of the user who posted the comment.
    #[getter]
    pub(crate) fn creator(&self) -> &str {
        &self.0.creator
    }

    /// Time when the comment was created.
    #[getter]
    pub(crate) fn created(&self) -> Timestamp {
        Timestamp(self.0.created)
    }

    /// Whether the comment is restricted to private visibility.
    #[getter]
    pub(crate) fn is_private(&self) -> bool {
        self.0.is_private
    }

    /// Tags applied to the comment.
    #[getter]
    pub(crate) fn tags(&self) -> FrozenSet<&IndexSet<String>> {
        FrozenSet(&self.0.tags)
    }

    fn __repr__(slf: &Bound<'_, Self>) -> String {
        let inner = &slf.borrow().0;
        format!(
            "<Comment {} #{} at {:p}>",
            inner.id,
            inner.count,
            slf.as_ptr()
        )
    }
}

impl From<native::Comment> for Comment {
    fn from(value: native::Comment) -> Self {
        Self(value)
    }
}

#[pyclass(module = "bugbite.bugzilla.objects", frozen, eq, str)]
#[derive(Debug, PartialEq, Eq, Display)]
pub(crate) struct Event(native::Event);

#[pymethods]
impl Event {
    /// Login identifier of the user who made the changes.
    #[getter]
    pub(crate) fn who(&self) -> &str {
        &self.0.who
    }

    /// Time when the changes were made.
    #[getter]
    pub(crate) fn when(&self) -> Timestamp {
        Timestamp(self.0.when)
    }

    /// Individual field changes recorded in this history event.
    #[getter]
    pub(crate) fn changes(&self) -> Vec<Change> {
        self.0.changes.clone().into_iter().map(Into::into).collect()
    }
}

impl From<native::Event> for Event {
    fn from(value: native::Event) -> Self {
        Self(value)
    }
}

#[pyclass(module = "bugbite.bugzilla.objects", frozen, eq)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Change(native::Change);

#[pymethods]
impl Change {
    /// Name of the bug or attachment field that was modified.
    #[getter]
    pub(crate) fn field_name(&self) -> &str {
        &self.0.field_name
    }

    /// Previous value removed from the field, if any.
    #[getter]
    pub(crate) fn removed(&self) -> Option<&str> {
        self.0.removed.as_deref()
    }

    /// New value added to the field, if any.
    #[getter]
    pub(crate) fn added(&self) -> Option<&str> {
        self.0.added.as_deref()
    }

    /// ID of the modified attachment, if the change applies to an attachment.
    #[getter]
    pub(crate) fn attachment_id(&self) -> Option<u64> {
        self.0.attachment_id
    }
}

impl From<native::Change> for Change {
    fn from(value: native::Change) -> Self {
        Self(value)
    }
}

/// Flag metadata attached to a Bugzilla bug or attachment.
#[pyclass(module = "bugbite.bugzilla.objects", frozen, eq, str)]
#[derive(Debug, PartialEq, Eq, Display, ToDict)]
pub(crate) struct Flag(native::Flag);

#[pymethods]
impl Flag {
    /// Flag name (e.g., ``"review"`` or ``"needinfo"``).
    #[getter]
    pub(crate) fn name(&self) -> &str {
        &self.0.name
    }

    /// Flag status symbol (``"+"``, ``"-"``, or ``"?"``).
    #[getter]
    pub(crate) fn status(&self) -> String {
        self.0.status.to_string()
    }

    /// Login identifier of the user who set the flag.
    #[getter]
    pub(crate) fn setter(&self) -> &str {
        &self.0.setter
    }

    /// Creation time of the flag.
    #[getter]
    pub(crate) fn created(&self) -> Timestamp {
        Timestamp(self.0.created)
    }

    /// Last modification time of the flag.
    #[getter]
    pub(crate) fn updated(&self) -> Timestamp {
        Timestamp(self.0.updated)
    }

    fn __repr__(slf: &Bound<'_, Self>) -> String {
        format!("<Flag {:?} at {:p}>", slf.borrow().0.name, slf.as_ptr())
    }
}

impl From<native::Flag> for Flag {
    fn from(value: native::Flag) -> Self {
        Self(value)
    }
}

/// Python extractor for `native::FlagChange` (parses strings like ``"review+"``).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FlagChange(native::FlagChange);

impl<'a, 'py> FromPyObject<'a, 'py> for FlagChange {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let s: String = obj.extract()?;
        let flag = s.parse()?;
        Ok(Self(flag))
    }
}

impl From<FlagChange> for native::FlagChange {
    fn from(value: FlagChange) -> Self {
        value.0
    }
}
