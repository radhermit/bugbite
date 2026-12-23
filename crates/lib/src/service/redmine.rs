use std::fmt;
use std::sync::{Arc, OnceLock};

use itertools::Itertools;
use reqwest::RequestBuilder;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;
use strum::{Display, EnumString, VariantNames};
use url::Url;

use crate::Error;
use crate::serde::{default_usize, is_usize};
use crate::traits::{JsonResponse, Merge, ParseResponse, WebService};

pub use super::Authentication;
use super::{AuthCache, ClientParameters, ServiceKind};

mod objects;
#[cfg(feature = "output")]
mod output;
mod request;

pub use objects::*;
pub use request::{get, search};

/// Default size of Redmine's max search results.
const DEFAULT_MAX_SEARCH_RESULTS: usize = 100;

/// Redmine service config.
#[skip_serializing_none]
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq)]
pub struct Config {
    pub base: Url,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(skip)]
    web_base_url: OnceLock<Option<Url>>,
    #[serde(flatten)]
    pub auth: Authentication,
    #[serde(flatten)]
    pub client: ClientParameters,

    /// Maximum number of results that can be returned by a search request.
    #[serde(
        default = "default_usize::<DEFAULT_MAX_SEARCH_RESULTS>",
        skip_serializing_if = "is_usize::<DEFAULT_MAX_SEARCH_RESULTS>"
    )]
    pub max_search_results: usize,
}

impl Config {
    pub fn new(base: &str) -> crate::Result<Self> {
        let base = base.trim_end_matches('/');
        let base = Url::parse(&format!("{base}/"))
            .map_err(|e| Error::InvalidValue(format!("invalid URL: {base}: {e}")))?;

        Ok(Self {
            base,
            name: Default::default(),
            web_base_url: Default::default(),
            auth: Default::default(),
            client: Default::default(),
            max_search_results: DEFAULT_MAX_SEARCH_RESULTS,
        })
    }

    /// Return the base URL for the service, removing any project subpath if it exists.
    fn web_base_url(&self) -> &Url {
        self.web_base_url
            .get_or_init(|| {
                if let Some((base, _project)) = self.base.as_str().split_once("/projects/")
                    && let Ok(url) = Url::parse(base)
                {
                    return Some(url);
                }
                None
            })
            .as_ref()
            .unwrap_or(&self.base)
    }
}

// TODO: remove this once authentication support is added
#[derive(Debug)]
struct Service {
    config: Config,
    client: reqwest::Client,
    _cache: ServiceCache,
    auth: AuthCache,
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

    /// Set the client parameters for the service.
    pub fn client(mut self, value: ClientParameters) -> Self {
        self.config.client.merge(value);
        self
    }

    /// Set the user for the service.
    pub fn user(mut self, value: &str) -> Self {
        self.config.auth.user = Some(value.to_string());
        self
    }

    /// Set the user's password for the service.
    pub fn password(mut self, value: &str) -> Self {
        self.config.auth.password = Some(value.to_string());
        self
    }

    /// Set the API key for the service.
    pub fn key(mut self, value: &str) -> Self {
        self.config.auth.key = Some(value.to_string());
        self
    }

    /// Set the shell command used to generate the API key for the service.
    pub fn key_command(mut self, value: &str) -> Self {
        self.config.auth.key_command = Some(value.to_string());
        self
    }

    /// Set the shell command used to generate the user's password for the service.
    pub fn password_command(mut self, value: &str) -> Self {
        self.config.auth.password_command = Some(value.to_string());
        self
    }

    /// Populate unset authentication fields from environment variables.
    pub fn from_env(mut self) -> crate::Result<Self> {
        self.config.auth.merge_env(self.config.name.as_deref())?;
        Ok(self)
    }

    /// Create a new service.
    pub fn build(self) -> crate::Result<Redmine> {
        self.config
            .name
            .as_deref()
            .map(super::validate_connection_name)
            .transpose()?;
        let client = self.config.client.build()?;

        Ok(Redmine(Arc::new(Service {
            config: self.config,
            client,
            _cache: Default::default(),
            auth: Default::default(),
        })))
    }
}

#[derive(Debug, Clone)]
pub struct Redmine(Arc<Service>);

impl TryFrom<Config> for Redmine {
    type Error = Error;

    fn try_from(config: Config) -> crate::Result<Self> {
        let builder = ServiceBuilder { config };
        builder.build()
    }
}

impl PartialEq for Redmine {
    fn eq(&self, other: &Self) -> bool {
        self.config() == other.config()
    }
}

impl fmt::Display for Redmine {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} -- {}", self.kind(), self.base_url())
    }
}

impl Redmine {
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
            .get_kind(ServiceKind::Redmine, name)?
            .into_redmine()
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
    pub fn item_url<I: fmt::Display>(&self, id: I) -> String {
        let base = self.config().web_base_url().as_str().trim_end_matches('/');
        format!("{base}/issues/{id}")
    }
}

/// Redmine REST API error response.
#[derive(Deserialize, Debug)]
pub struct ServiceError {
    pub errors: Vec<String>,
}

impl From<ServiceError> for Error {
    fn from(value: ServiceError) -> Self {
        Self::Service(super::ServiceError::Redmine(value))
    }
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let errors = self
            .errors
            .iter()
            .map(|msg| format!("  - {msg}"))
            .join("\n");

        write!(
            f,
            "server rejected the request with these violations:\n{errors}"
        )
    }
}

impl JsonResponse for Redmine {}

impl ParseResponse for Redmine {
    type ServiceError = ServiceError;

    async fn parse_response<T>(&self, response: reqwest::Response) -> crate::Result<T>
    where
        T: DeserializeOwned,
    {
        self.parse_json(response).await
    }
}

impl WebService for Redmine {
    const API_VERSION: &'static str = "5.1";

    fn inject_auth(
        &self,
        request: RequestBuilder,
        required: bool,
    ) -> crate::Result<RequestBuilder> {
        let auth = &self.config().auth;
        if let Some(key) = auth.resolve_key(&self.0.auth)? {
            Ok(request.header("X-Redmine-API-Key", key))
        } else if let Some(user) = &auth.user
            && let Some(pass) = auth.resolve_password(&self.0.auth)?
        {
            Ok(request.basic_auth(user, Some(pass)))
        } else if !required {
            Ok(request)
        } else {
            Err(Error::Auth)
        }
    }
}

impl Redmine {
    /// Return the base URL for the service.
    pub fn base_url(&self) -> &Url {
        &self.0.config.base
    }

    /// Return the service variant.
    pub fn kind(&self) -> ServiceKind {
        ServiceKind::Redmine
    }

    /// Return the name of the connection if it exists.
    pub fn name(&self) -> Option<&str> {
        self.0.config.name.as_deref()
    }
}

#[derive(Display, EnumString, VariantNames, Debug, Eq, PartialEq, Hash, Clone, Copy)]
#[strum(serialize_all = "kebab-case")]
pub enum IssueField {
    /// person the issue is assigned to
    Assignee,
    /// person who created the issue
    Author,
    /// time when the issue was closed
    Closed,
    /// time when the issue was created
    Created,
    /// issue ID
    Id,
    /// issue priority
    Priority,
    /// issue status
    Status,
    /// issue subject
    Subject,
    /// issue type
    Tracker,
    /// time when the issue was last updated
    Updated,
}

#[derive(Deserialize, Serialize, Debug, Default, Clone)]
pub struct ServiceCache {}

#[cfg(all(test, unix))]
mod tests {
    use std::assert_matches;

    use wiremock::matchers;

    use crate::test::*;
    use crate::traits::RequestSend;

    use super::*;

    #[tokio::test]
    async fn key_command() {
        let server = TestServer::new().await;
        server
            .respond_match(
                matchers::header("X-Redmine-API-Key", "generated"),
                200,
                TESTDATA_PATH.join("redmine/get/single.json"),
            )
            .await;

        // generated key is injected into requests
        let service = Redmine::builder(server.uri())
            .unwrap()
            .key_command("echo generated")
            .build()
            .unwrap();
        service.get([1]).send().await.unwrap();

        // command failures are propagated
        let service = Redmine::builder(server.uri())
            .unwrap()
            .key_command("exit 1")
            .build()
            .unwrap();
        let err = service.get([1]).send().await.unwrap_err();
        assert_matches!(err, Error::Config(_));
        assert_err_re!(err, "auth command failed");
    }

    #[tokio::test]
    async fn password_command() {
        let server = TestServer::new().await;
        server
            .respond_match(
                matchers::header("Authorization", "Basic dXNlcjpnZW5lcmF0ZWQ="),
                200,
                TESTDATA_PATH.join("redmine/get/single.json"),
            )
            .await;

        // generated password is injected into requests
        let service = Redmine::builder(server.uri())
            .unwrap()
            .user("user")
            .password_command("echo generated")
            .build()
            .unwrap();
        service.get([1]).send().await.unwrap();

        // command failures are propagated
        let service = Redmine::builder(server.uri())
            .unwrap()
            .user("user")
            .password_command("exit 1")
            .build()
            .unwrap();
        let err = service.get([1]).send().await.unwrap_err();
        assert_matches!(err, Error::Config(_));
        assert_err_re!(err, "auth command failed");

        // password command isn't run without a user
        server.reset().await;
        server
            .respond(200, TESTDATA_PATH.join("redmine/get/single.json"))
            .await;
        let service = Redmine::builder(server.uri())
            .unwrap()
            .password_command("exit 1")
            .build()
            .unwrap();
        service.get([1]).send().await.unwrap();
    }
}
