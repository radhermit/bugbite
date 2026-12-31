use std::fmt;
use std::future::Future;
use std::path::PathBuf;

use async_stream::try_stream;
use futures_util::{Stream, StreamExt, TryStreamExt, stream};
use indexmap::IndexMap;
use reqwest::RequestBuilder;
use serde::de::DeserializeOwned;
use tracing::{Level, debug, enabled, trace};
use winnow::error::{ContextError, ParseError};
use winnow::prelude::*;

use crate::Error;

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

impl Merge<PathBuf, PathBuf> for PathBuf {
    fn merge(&mut self, other: PathBuf) -> PathBuf {
        if self.is_empty() {
            other
        } else {
            std::mem::take(self)
        }
    }
}

impl<T> Merge<Option<T>, Option<T>> for Option<T> {
    fn merge(&mut self, other: Option<T>) -> Option<T> {
        other.or_else(|| self.take())
    }
}

impl<K, V> Merge<Self, Self> for IndexMap<K, V>
where
    K: Eq + std::hash::Hash,
{
    fn merge(&mut self, other: Self) -> Self {
        let mut map = std::mem::take(self);
        map.extend(other);
        map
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

/// Inject service authentication data into a request.
pub(crate) trait InjectAuth: Sized {
    /// Authentication required for request.
    fn auth<W: WebService>(self, service: &W) -> crate::Result<Self>;

    /// Authentication optional for request.
    fn auth_optional<W: WebService>(self, service: &W) -> crate::Result<Self>;
}

impl InjectAuth for RequestBuilder {
    fn auth<W: WebService>(self, service: &W) -> crate::Result<Self> {
        service.inject_auth(self, true)
    }

    fn auth_optional<W: WebService>(self, service: &W) -> crate::Result<Self> {
        service.inject_auth(self, false)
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
