use std::future::Future;
use std::io::{Write, stdout};
use std::{fmt, fs};

use async_stream::try_stream;
use camino::Utf8PathBuf;
use futures_util::{Stream, StreamExt, TryStreamExt, stream};
use reqwest::RequestBuilder;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tracing::{Level, debug, enabled, trace};
use winnow::error::{ContextError, ParseError};
use winnow::prelude::*;

use crate::Error;
use crate::utils::config_dir;

/// Return true if a type contains a given object, otherwise false.
pub trait Contains<T> {
    fn contains(&self, obj: &T) -> bool;
}

/// Render an object in search context into a formatted string using the given fields.
pub trait RenderSearch<T> {
    fn render(&self, fields: &[T]) -> String;
}

/// Encode a type into the expected API name.
pub(crate) trait Api {
    fn api(&self) -> String;
}

/// Implement Api trait for given types.
#[macro_export]
macro_rules! impl_api {
    ($($type:ty),+) => {$(
        impl Api for $type {
            fn api(&self) -> String {
                self.to_string()
            }
        }
    )+};
}

impl_api!(String, &str, u64, usize, i64);

impl<T: Api> Api for &T {
    fn api(&self) -> String {
        (*self).api()
    }
}

pub trait Merge<T = Self, Output = ()> {
    fn merge(&mut self, other: T) -> Output;
}

impl<T> Merge<Option<T>, Option<T>> for Option<T> {
    fn merge(&mut self, other: Option<T>) -> Option<T> {
        other.or_else(|| self.take())
    }
}

/// Trait for types that can be parsed from a `winnow` character stream.
pub(crate) trait Parse: Sized {
    /// Parses `Self` from the front of `input`, advancing the stream cursor.
    fn parse(input: &mut &str) -> ModalResult<Self>;

    /// Parses `Self` from a complete string slice, requiring full consumption.
    fn parse_str(s: &str) -> Result<Self, ParseError<&str, ContextError>> {
        Self::parse.parse(s)
    }
}

pub trait RequestSend {
    type Output;

    fn send(&self) -> impl Future<Output = crate::Result<Self::Output>>;
}

/// Request support for streaming via pagination.
pub(crate) trait RequestPagedStream: Clone {
    type Item;

    /// Return the maximum allowed concurrent requests.
    fn concurrent(&self) -> Option<usize>;
    /// Return the page size if paging is enabled.
    fn paged(&mut self) -> Option<usize>;
    /// Iterator of consecutive, paged requests.
    fn paged_requests(self, paged: Option<usize>) -> impl Iterator<Item = Self>;
    /// Return the matching vector of items for a given request.
    fn send(self) -> impl Future<Output = crate::Result<Vec<Self::Item>>>;

    /// Return the matching stream of items for a given request.
    fn paged_stream(mut self) -> impl Stream<Item = crate::Result<Self::Item>> {
        // determine the number of requests to process concurrently
        let concurrent = self.concurrent().unwrap_or(1);

        // determine if request paging is enabled
        let paged = self.paged();

        // convert request into iterator of requests
        let requests = self.paged_requests(paged);

        // convert iterator of requests into buffered stream of futures
        let mut futures = stream::iter(requests)
            .map(|r| r.send())
            .buffered(concurrent);

        // flatten buffered stream into a stream of individual items
        try_stream! {
            while let Some(items) = futures.try_next().await? {
                let count = items.len();
                for item in items {
                    yield item;
                }
                match paged {
                    Some(size) if count == size => (),
                    _ => break,
                }
            }
        }
    }
}

pub trait RequestTemplate: Serialize {
    type Params: for<'a> Deserialize<'a> + Merge;
    const TYPE: &'static str;

    /// Name of the service connection if it exists.
    fn connection_name(&self) -> Option<&str>;

    /// Parameters for the related request.
    fn params(&mut self) -> &mut Self::Params;

    /// Return the config path for a template file.
    fn config_path(&self, value: &str) -> crate::Result<Utf8PathBuf> {
        if value.contains(std::path::is_separator) {
            return Ok(Utf8PathBuf::from(value));
        }

        match (self.connection_name(), config_dir()?) {
            (Some(name), Some(dir)) => {
                Ok(dir.join(format!("templates/{name}/{}/{value}", Self::TYPE)))
            }
            _ => Ok(Utf8PathBuf::from(value)),
        }
    }

    /// Load a request template from a given name or path.
    fn load_template(&mut self, value: &str) -> crate::Result<&mut Self> {
        if value.trim().is_empty() {
            return Err(Error::InvalidValue(format!(
                "invalid template name: {value:?}"
            )));
        }

        let path = self.config_path(value)?;
        let data = fs::read_to_string(&path)
            .map_err(|e| Error::InvalidValue(format!("failed loading template: {value}: {e}")))?;
        let params = toml::from_str(&data)
            .map_err(|e| Error::InvalidValue(format!("failed parsing template: {value}: {e}")))?;
        self.params().merge(params);

        Ok(self)
    }

    /// Save a request template to a given name or path.
    fn save_template(&self, value: &str) -> crate::Result<()> {
        if value.trim().is_empty() {
            return Err(Error::InvalidValue(format!(
                "invalid template name: {value:?}"
            )));
        }

        let data = toml::to_string(self)
            .map_err(|e| Error::InvalidValue(format!("failed serializing template: {e}")))?;
        if data.trim().is_empty() {
            return Err(Error::InvalidValue(format!(
                "empty request template: {value}"
            )));
        }

        if value == "-" {
            write!(stdout(), "{data}")?;
        } else {
            let path = self.config_path(value)?;
            fs::create_dir_all(path.parent().expect("invalid template path"))
                .map_err(|e| Error::IO(format!("failed creating template dir: {e}")))?;
            fs::write(&path, data)
                .map_err(|e| Error::IO(format!("failed saving template: {value}: {e}")))?;
        }

        Ok(())
    }
}

/// Inject service authentication data into a request.
pub(crate) trait InjectAuth: Sized {
    /// Authentication required for request.
    fn auth<W: WebService>(self, service: &W) -> crate::Result<Self>;

    /// Authentication optional for request.
    fn auth_optional<W: WebService>(self, service: &W) -> Self;
}

impl InjectAuth for RequestBuilder {
    fn auth<W: WebService>(self, service: &W) -> crate::Result<Self> {
        service.inject_auth(self, true)
    }

    fn auth_optional<W: WebService>(self, service: &W) -> Self {
        service
            .inject_auth(self, false)
            .expect("failed injecting optional auth")
    }
}

/// Trait for parsing service response data.
pub(crate) trait ParseResponse {
    type ServiceError: DeserializeOwned + Into<Error> + fmt::Debug;

    /// Parse a raw response into a service response.
    async fn parse_response<T>(&self, response: reqwest::Response) -> crate::Result<T>
    where
        T: DeserializeOwned;
}

/// Trait for parsing service response data that uses JSON.
pub(crate) trait JsonResponse: ParseResponse {
    /// Parse JSON-formatted response data.
    async fn parse_json<T>(&self, response: reqwest::Response) -> crate::Result<T>
    where
        T: DeserializeOwned,
    {
        trace!("{response:?}");

        let status = response.status();
        let data = response.bytes().await?;

        // output raw response data
        if enabled!(Level::DEBUG) {
            let data = if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&data) {
                serde_json::to_string_pretty(&value).unwrap()
            } else {
                String::from_utf8_lossy(&data).to_string()
            };

            debug!("response data:\n{data}");
        }

        if !status.is_success() {
            // handle HTTP error codes
            if let Ok(error) = serde_json::from_slice::<Self::ServiceError>(&data) {
                // service returned error
                Err(error.into())
            } else {
                Err(Error::Http(status))
            }
        } else {
            // handle parsing failures mapping them to JSON paths
            let deserializer = &mut serde_json::Deserializer::from_slice(&data);
            match serde_path_to_error::deserialize(deserializer) {
                Ok(data) => Ok(data),
                Err(e) => {
                    if let Ok(error) = serde_json::from_slice::<Self::ServiceError>(&data) {
                        // service returned error for non-error response
                        Err(error.into())
                    } else {
                        Err(Error::InvalidResponse(e.to_string()))
                    }
                }
            }
        }
    }
}

pub(crate) trait WebService: ParseResponse + fmt::Display {
    #[allow(dead_code)]
    const API_VERSION: &'static str;

    /// Inject authentication into a request before it's sent.
    fn inject_auth(&self, request: RequestBuilder, required: bool)
    -> crate::Result<RequestBuilder>;
}

#[cfg(test)]
mod tests {
    use std::env;

    use camino_tempfile::tempdir;

    use crate::service::bugzilla::Bugzilla;
    use crate::test::*;

    use super::*;

    #[tokio::test]
    async fn request_template() {
        let server = TestServer::new().await;
        let service = Bugzilla::new(server.uri()).unwrap();
        let mut request1 = service.search();
        let mut request2 = service.search();

        // invalid names
        for name in [" ", "", "\t"] {
            let err = request1.save_template(name).unwrap_err();
            assert_err_re!(err, "invalid template name: ");
            let err = request2.load_template(name).unwrap_err();
            assert_err_re!(err, "invalid template name: ");
        }

        // empty template
        let err = request1.save_template("test").unwrap_err();
        assert_err_re!(err, "empty request template: test");

        // create temporary config dir
        let dir = tempdir().unwrap();
        env::set_current_dir(dir.path()).unwrap();
        let path = dir.path().join("dir/template");

        let time = "1d".parse().unwrap();
        request1 = request1.created(time);

        // save to specific path
        request1.save_template(path.as_str()).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap().trim(),
            r#"created = "1d""#
        );
        assert_ne!(request1, request2);
        request2.load_template(path.as_str()).unwrap();
        assert_eq!(request1, request2);

        // unnamed services save to current working directory
        request1.save_template("test").unwrap();
        assert_eq!(
            fs::read_to_string("test").unwrap().trim(),
            r#"created = "1d""#
        );
        request2.load_template("test").unwrap();
        assert_eq!(request1, request2);

        // named services save to config dir path
        let service = Bugzilla::builder(server.uri())
            .unwrap()
            .name("service")
            .build()
            .unwrap();
        let time = "2d".parse().unwrap();
        let request1 = service.search().created(time);
        let mut request2 = service.search();

        // depends on linux specific config dir handling
        if cfg!(target_os = "linux") {
            // $XDG_CONFIG_HOME takes precedence over $HOME
            unsafe {
                env::set_var("HOME", dir.path());
                env::set_var("XDG_CONFIG_HOME", dir.path());
            }
            request1.save_template("test").unwrap();
            assert_eq!(
                fs::read_to_string("bugbite/templates/service/search/test")
                    .unwrap()
                    .trim(),
                r#"created = "2d""#
            );
            request2.load_template("test").unwrap();
            assert_eq!(request1, request2);

            // $HOME is used when $XDG_CONFIG_HOME is unset
            unsafe { env::remove_var("XDG_CONFIG_HOME") };
            request1.save_template("test").unwrap();
            assert_eq!(
                fs::read_to_string(".config/bugbite/templates/service/search/test")
                    .unwrap()
                    .trim(),
                r#"created = "2d""#
            );
            request2.load_template("test").unwrap();
            assert_eq!(request1, request2);
        }
    }
}
