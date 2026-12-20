use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fmt, io, str};

use byte_unit::Byte;
use bytes::Bytes;
use itertools::Itertools;
use serde::{Deserialize, Serialize};
use serde_with::{base64::Base64, serde_as, skip_serializing_none};
use strum::{Display, EnumIter, EnumString, VariantNames};
use tempfile::tempdir;
use url::Url;

use crate::Error;
use crate::service::bugzilla::Bugzilla;
pub use crate::service::bugzilla::objects::FlagChange;
use crate::traits::{InjectAuth, Merge, ParseResponse, RequestSend};

/// Compression variants supported by attachments.
#[derive(
    Display, EnumIter, EnumString, VariantNames, Default, Eq, PartialEq, Debug, Clone, Copy,
)]
#[strum(serialize_all = "lowercase")]
pub enum Compression {
    Bz2,
    Gz,
    Lz,
    #[default]
    Xz,
    Zstd,
}

impl Compression {
    fn cmd(&self) -> &str {
        match self {
            Self::Bz2 => "bzip2",
            Self::Gz => "gzip",
            Self::Lz => "lzip",
            Self::Xz => "xz",
            Self::Zstd => "zstd",
        }
    }

    fn run(&self, path: &Path, tempdir: &Path) -> crate::Result<String> {
        let file_name = path
            .file_name()
            .map(|s| s.to_string_lossy())
            .ok_or_else(|| {
                Error::InvalidValue(format!("src missing file name: {}", path.display()))
            })?;
        let src = File::open(path)
            .map_err(|e| Error::InvalidValue(format!("invalid src: {}: {e}", path.display())))?;

        let name = format!("{file_name}.{self}");
        let dest = File::create(tempdir.join(&name))
            .map_err(|e| Error::InvalidValue(format!("failed creating file: {name}: {e}")))?;
        let tool = self.cmd();
        let mut cmd = Command::new(tool);
        cmd.arg("-c").stdin(src).stdout(dest);

        match cmd.status() {
            Ok(status) if status.success() => Ok(name),
            Ok(_) => Err(Error::InvalidValue(format!(
                "failed compressing file: {}",
                path.display()
            ))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Err(Error::InvalidValue(format!(
                "failed compressing file: {}: {tool} not available",
                path.display()
            ))),
            Err(e) => Err(Error::InvalidValue(format!(
                "failed compressing file: {}: {e}",
                path.display()
            ))),
        }
    }
}

/// Try to detect data content type use `file` then via `infer, and finally falling back to
/// generic text-based vs binary data.
fn get_mime_type<P: AsRef<Path>>(path: P, data: &[u8]) -> String {
    if let Ok(value) = crate::utils::get_mime_type(path) {
        value
    } else if let Some(kind) = infer::get(data) {
        kind.mime_type().to_string()
    } else if str::from_utf8(data).is_ok() {
        "text/plain".to_string()
    } else {
        "application/octet-stream".to_string()
    }
}

/// Create a tarball from a given source directory into a given destination file path.
fn tar<P1, P2>(src: P1, dest_dir: P2) -> crate::Result<String>
where
    P1: AsRef<Path>,
    P2: AsRef<Path>,
{
    let src = src.as_ref();
    let dest_dir = dest_dir.as_ref();
    let src = src.canonicalize().map_err(|e| {
        Error::InvalidValue(format!("invalid tarball source: {}: {e}", src.display()))
    })?;
    let src_file_name = src
        .file_name()
        .ok_or_else(|| Error::InvalidValue(format!("invalid tarball source: {}", src.display())))?;
    let dest_file_name = format!("{}.tar", src_file_name.to_string_lossy());
    let dest = dest_dir.join(&dest_file_name);

    // create destination tar file
    let tar_file = File::create(&dest).map_err(|e| {
        Error::InvalidValue(format!("failed creating tarball: {}: {e}", dest.display()))
    })?;

    // recursively add all files inside src directory to tarball
    let mut archive = tar::Builder::new(tar_file);
    archive.append_dir_all(src_file_name, &src).map_err(|e| {
        Error::InvalidValue(format!("failed writing tarball: {}: {e}", dest.display()))
    })?;

    // finalize tarball
    archive
        .finish()
        .map_err(|e| Error::InvalidValue(format!("failed finalizing tarball: {e}")))?;

    Ok(dest_file_name)
}

/// Attachment object.
#[derive(Debug, Default)]
pub struct Attachment {
    /// Path to the attachment.
    pub path: PathBuf,

    /// Comment related to the attachment.
    pub comment: Option<String>,

    /// Attachment description, by default the submitted file name is used.
    pub description: Option<String>,

    /// Attachment flags.
    pub flags: Option<Vec<FlagChange>>,

    /// MIME type of the attachment.
    pub mime_type: Option<String>,

    /// Attachment file name, by default the submitted file name is used.
    pub name: Option<String>,

    /// Attachment is a patch file.
    pub is_patch: Option<bool>,

    /// Mark the attachment private on creation.
    pub is_private: Option<bool>,

    /// Compress the attachment using a given compression type.
    pub compress: Option<Compression>,

    /// Automatically compress the attachment if it exceeds a given size in MB.
    pub auto_compress: Option<Byte>,

    /// Automatically truncate plain text attachments if exceeding a number of lines.
    pub auto_truncate: Option<usize>,
}

impl Merge for Attachment {
    fn merge(&mut self, other: Self) {
        *self = Self {
            path: self.path.merge(other.path),
            comment: self.comment.merge(other.comment),
            description: self.description.merge(other.description),
            flags: self.flags.merge(other.flags),
            mime_type: self.mime_type.merge(other.mime_type),
            name: self.name.merge(other.name),
            is_patch: self.is_patch.merge(other.is_patch),
            is_private: self.is_private.merge(other.is_private),
            compress: self.compress.merge(other.compress),
            auto_compress: self.auto_compress.merge(other.auto_compress),
            auto_truncate: self.auto_truncate.merge(other.auto_truncate),
        }
    }
}

impl Attachment {
    /// Create a new attachment using a given path.
    pub fn new<P: AsRef<Path>>(path: P) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            ..Default::default()
        }
    }

    /// Set the attachment comment.
    pub fn comment<S: fmt::Display>(mut self, value: Option<S>) -> Self {
        self.comment = value.map(|s| s.to_string());
        self
    }

    /// Set the attachment description.
    pub fn flags<I>(mut self, value: Option<I>) -> Self
    where
        I: IntoIterator<Item = FlagChange>,
    {
        self.flags = value.map(|i| i.into_iter().collect());
        self
    }

    /// Set the attachment description.
    pub fn description<S: fmt::Display>(mut self, value: Option<S>) -> Self {
        self.description = value.map(|s| s.to_string());
        self
    }

    /// Set the attachment MIME type.
    pub fn mime_type<S: fmt::Display>(mut self, value: Option<S>) -> Self {
        self.mime_type = value.map(|s| s.to_string());
        self
    }

    /// Set the attachment name.
    pub fn name<S: fmt::Display>(mut self, value: Option<S>) -> Self {
        self.name = value.map(|s| s.to_string());
        self
    }

    /// Compress the attachment using a given compression type.
    pub fn compress(mut self, value: Option<Compression>) -> Self {
        self.compress = value;
        self
    }

    /// Automatically compress the attachment if it exceeds a given size in MB.
    pub fn auto_compress(mut self, value: Option<Byte>) -> Self {
        self.auto_compress = value;
        self
    }

    /// Conditionally truncate a text attachment to the last count of lines.
    ///
    /// If the attachment MIME type does not match text/* this setting is ignored.
    pub fn auto_truncate(mut self, value: Option<usize>) -> Self {
        // inject file size compression trigger if none was specified
        if value.is_some() && self.auto_compress.is_none() {
            let size = "1000KiB".parse().unwrap();
            self.auto_compress = Some(size);
        }
        self.auto_truncate = value;
        self
    }

    /// Attachment is a patch file.
    pub fn is_patch(mut self, value: Option<bool>) -> Self {
        self.is_patch = value;
        self
    }

    /// Mark the attachment private on creation.
    pub fn is_private(mut self, value: Option<bool>) -> Self {
        self.is_private = value;
        self
    }

    /// Build an attachment for request submission.
    fn build<'a>(
        &'a self,
        ids: &'a [String],
        temp_dir_path: &Path,
    ) -> crate::Result<RequestAttachment<'a>> {
        let path_is_dir = self.path.is_dir();
        let mut path = self.path.clone();
        let mut file_name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .ok_or_else(|| {
                Error::InvalidValue(format!("attachment missing file name: {}", path.display()))
            })?;

        // create directory tarball
        let is_patch = self.is_patch.unwrap_or_default();
        if path_is_dir {
            if let Some(value) = self.mime_type.as_deref() {
                return Err(Error::InvalidValue(format!(
                    "MIME type invalid for directory targets: {value}"
                )));
            };

            if is_patch {
                return Err(Error::InvalidValue(
                    "patch type invalid for directory targets".to_string(),
                ));
            };

            if path.read_dir()?.next().is_none() {
                return Err(Error::InvalidValue(format!(
                    "empty directory target: {}",
                    path.display()
                )));
            }

            file_name = tar(&path, temp_dir_path)?;
            path = temp_dir_path.join(&file_name);
        }

        let mut data = fs::read(&path).map_err(|e| {
            Error::InvalidValue(format!(
                "failed reading attachment: {}: {e}",
                path.display()
            ))
        })?;
        if data.is_empty() {
            return Err(Error::InvalidValue(format!(
                "empty attachment: {}",
                path.display()
            )));
        }
        let mut mime_type = get_mime_type(&path, &data);

        // determine if a file of a given size will be auto-compressed
        let auto_compress = |bytes: usize| -> bool {
            self.auto_compress
                .map(|x| x < Byte::from(bytes))
                .unwrap_or_default()
        };

        // optionally truncate text files
        if auto_compress(data.len())
            && let Some(count) = self.auto_truncate
            && mime_type.starts_with("text/")
        {
            path = temp_dir_path.join(&file_name);
            let s = String::from_utf8(data).map_err(|e| {
                Error::InvalidValue(format!("invalid attachment file: {}: {e}", path.display()))
            })?;
            let content: Vec<_> = s.lines().rev().take(count).collect();
            data = content.into_iter().rev().join("\n").into_bytes();
            fs::write(&path, &data)
                .map_err(|e| Error::InvalidValue(format!("failed writing truncated file: {e}")))?;
        }

        // compress attachment if dir target, forced, or triggered by size
        if path_is_dir
            || (self.compress.is_some() && self.auto_compress.is_none())
            || auto_compress(data.len())
        {
            let compress = self.compress.unwrap_or_default();
            file_name = compress.run(&path, temp_dir_path)?;
            path = temp_dir_path.join(&file_name);
            data = fs::read(&path).map_err(|e| {
                Error::InvalidValue(format!(
                    "failed reading compressed attachment: {file_name}: {e}"
                ))
            })?;
            mime_type = get_mime_type(path, &data);
        }

        Ok(RequestAttachment {
            ids,
            data: data.into(),
            content_type: self.mime_type.clone().unwrap_or(mime_type),
            file_name: self.name.clone().unwrap_or(file_name.clone()),
            summary: self.description.clone().unwrap_or(file_name),
            comment: self.comment.as_deref().unwrap_or_default(),
            is_patch,
            is_private: self.is_private.unwrap_or_default(),
            flags: self.flags.as_deref(),
        })
    }
}

/// Attachment object used for request submission.
#[serde_as]
#[skip_serializing_none]
#[derive(Serialize, Debug)]
struct RequestAttachment<'a> {
    ids: &'a [String],
    #[serde_as(as = "Base64")]
    data: Bytes,
    file_name: String,
    content_type: String,
    summary: String,
    comment: &'a str,
    is_patch: bool,
    is_private: bool,
    flags: Option<&'a [FlagChange]>,
}

#[derive(Debug)]
pub struct Request {
    service: Bugzilla,

    /// Bug IDs or aliases to add the attachment(s) to.
    pub ids: Vec<String>,

    /// Attachments that will be added.
    pub attachments: Vec<Attachment>,
}

impl Request {
    /// Create a new request.
    pub(crate) fn new<I>(service: Bugzilla, ids: I) -> Self
    where
        I: IntoIterator,
        I::Item: fmt::Display,
    {
        Self {
            service,
            ids: ids.into_iter().map(|s| s.to_string()).collect(),
            attachments: Default::default(),
        }
    }

    /// Generate the URL for the request.
    fn url(&self) -> crate::Result<Url> {
        let id = self
            .ids
            .first()
            .ok_or_else(|| Error::InvalidRequest("no IDs specified".to_string()))?;

        let url = self
            .service
            .config()
            .base
            .join(&format!("rest/bug/{id}/attachment"))?;

        Ok(url)
    }

    /// Attachments to add to the target bugs.
    pub fn attachments<I>(mut self, values: I) -> Self
    where
        I: IntoIterator<Item = Attachment>,
    {
        self.attachments.extend(values);
        self
    }
}

/// Bugzilla REST API response to an attachment create request.
///
/// https://bugzilla.readthedocs.io/en/latest/api/core/v1/attachment.html#create-attachment
#[derive(Deserialize, Debug)]
struct Response {
    ids: Vec<u64>,
}

impl RequestSend for Request {
    type Output = Vec<Vec<u64>>;

    async fn send(&self) -> crate::Result<Self::Output> {
        let url = self.url()?;

        if self.attachments.is_empty() {
            return Err(Error::InvalidRequest(
                "no attachments specified".to_string(),
            ));
        };

        // create temporary directory used for creating transient attachment files
        let temp_dir = tempdir()
            .map_err(|e| Error::InvalidValue(format!("failed acquiring temporary dir: {e}")))?;

        let mut futures = vec![];
        for attachment in &self.attachments {
            let attachment = attachment.build(&self.ids, temp_dir.path())?;
            futures.push(
                self.service
                    .client()
                    .post(url.clone())
                    .json(&attachment)
                    .auth(&self.service)?
                    .send(),
            )
        }

        let mut attachment_ids = vec![];
        for future in futures {
            let response = future.await?;
            let data: Response =
                self.service.parse_response(response).await.map_err(|e| {
                    Error::InvalidResponse(format!("attachment create request: {e}"))
                })?;
            attachment_ids.push(data.ids);
        }

        Ok(attachment_ids)
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use crate::test::*;

    use super::*;

    #[tokio::test]
    async fn request() {
        let server = TestServer::new().await;
        let service = Bugzilla::new(server.uri()).unwrap();

        // no IDs
        let ids = Vec::<u32>::new();
        let err = service.attachment().create(ids).send().await.unwrap_err();
        assert_matches!(err, Error::InvalidRequest(_));
        assert_err_re!(err, "no IDs specified");

        // no attachments
        let err = service.attachment().create([1]).send().await.unwrap_err();
        assert_matches!(err, Error::InvalidRequest(_));
        assert_err_re!(err, "no attachments specified");
    }
}
