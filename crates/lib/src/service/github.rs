use std::fmt;
use std::sync::Arc;

use reqwest::RequestBuilder;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;
use url::Url;

use crate::Error;
use crate::traits::{JsonResponse, Merge, ParseResponse, WebService};

use super::{ClientParameters, ServiceKind};

mod objects;
#[cfg(feature = "output")]
mod output;
mod request;

pub use objects::*;
pub use request::{get, search};

#[derive(Deserialize, Serialize, Debug, Default, Clone, PartialEq)]
pub struct Authentication {
    pub user: Option<String>,
    pub token: Option<String>,
}

/// Github service config.
#[skip_serializing_none]
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct Config {
    pub base: Url,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(flatten)]
    pub auth: Authentication,
    #[serde(flatten)]
    pub client: ClientParameters,
}

impl Config {
    pub fn new(base: &str) -> crate::Result<Self> {
        let base = base.trim_end_matches('/');
        let base = Url::parse(&format!("{base}/"))
            .map_err(|e| Error::InvalidValue(format!("invalid URL: {base}: {e}")))?;

        Ok(Self {
            base,
            name: Default::default(),
            auth: Default::default(),
            client: Default::default(),
        })
    }
}

#[derive(Debug)]
struct Service {
    config: Config,
    client: reqwest::Client,
    _cache: ServiceCache,
}

#[derive(Debug)]
pub struct ServiceBuilder {
    config: Config,
}

impl ServiceBuilder {
    /// Set the connection name for the service.
    pub fn name(mut self, name: &str) -> Self {
        self.config.name = Some(name.to_string());
        self
    }

    pub fn client(mut self, value: ClientParameters) -> Self {
        self.config.client.merge(value);
        self
    }

    /// Create a new service.
    pub fn build(self) -> crate::Result<Github> {
        self.config
            .name
            .as_deref()
            .map(super::validate_connection_name)
            .transpose()?;
        let client = self.config.client.build()?;

        Ok(Github(Arc::new(Service {
            config: self.config,
            client,
            _cache: Default::default(),
        })))
    }
}

#[derive(Debug, Clone)]
pub struct Github(Arc<Service>);

impl PartialEq for Github {
    fn eq(&self, other: &Self) -> bool {
        self.config() == other.config()
    }
}

impl fmt::Display for Github {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} -- {}", self.kind(), self.base_url())
    }
}

impl Github {
    /// Create a new Service using a given base URL.
    pub fn new(base: &str) -> crate::Result<Self> {
        Self::builder(base)?.build()
    }

    /// Create a new Service builder using a given base URL.
    pub fn builder(base: &str) -> crate::Result<ServiceBuilder> {
        Ok(ServiceBuilder {
            config: Config::new(base)?,
        })
    }

    /// Create a new Service builder using a given connection name or URL.
    pub fn config_builder(
        config: &crate::config::Config,
        name: Option<&str>,
    ) -> crate::Result<ServiceBuilder> {
        let config = config
            .get_kind(ServiceKind::Github, name)?
            .into_github()
            .unwrap();
        Ok(ServiceBuilder { config })
    }

    pub fn config(&self) -> &Config {
        &self.0.config
    }

    pub fn client(&self) -> &reqwest::Client {
        &self.0.client
    }

    /// Return the website URL for an item ID.
    pub fn item_url<I: std::fmt::Display>(&self, id: I) -> String {
        let base = self.base_url().as_str().trim_end_matches('/');
        format!("{base}/issues/{id}")
    }
}

/// Github REST API error response.
#[derive(Deserialize, Debug)]
pub struct ServiceError {
    pub code: String,
    pub message: String,
}

impl From<ServiceError> for Error {
    fn from(value: ServiceError) -> Self {
        Self::Service(super::ServiceError::Github(value))
    }
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl JsonResponse for Github {}

impl ParseResponse for Github {
    type ServiceError = ServiceError;

    async fn parse_response<T>(&self, response: reqwest::Response) -> crate::Result<T>
    where
        T: DeserializeOwned,
    {
        self.parse_json(response).await
    }
}

impl WebService for Github {
    const API_VERSION: &'static str = "2022-11-28";

    fn inject_auth(
        &self,
        _request: RequestBuilder,
        _required: bool,
    ) -> crate::Result<RequestBuilder> {
        unimplemented!("authentication unsupported")
    }
}

impl Github {
    /// Return the base URL for the service.
    pub fn base_url(&self) -> &Url {
        &self.0.config.base
    }

    /// Return the service variant.
    pub fn kind(&self) -> ServiceKind {
        ServiceKind::Github
    }

    /// Return the name of the connection if it exists.
    pub fn name(&self) -> Option<&str> {
        self.0.config.name.as_deref()
    }
}

#[derive(Deserialize, Serialize, Debug, Default, Clone)]
pub struct ServiceCache {}
