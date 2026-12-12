use std::convert::Infallible;
use std::str::FromStr;
use std::time::Duration;
use std::{fmt, fs};

use camino::Utf8PathBuf;
use enum_as_inner::EnumAsInner;
use serde::{Deserialize, Serialize};
use serde_with::{DeserializeFromStr, SerializeDisplay};
use strum::{AsRefStr, Display, EnumIter, EnumString, VariantNames};
use url::Url;
use winnow::combinator::repeat;
use winnow::prelude::*;
use winnow::token::{one_of, take_while};

use crate::Error;
use crate::traits::Merge;

pub mod bugzilla;
pub mod github;
pub mod redmine;

static USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

/// Supported service variants
#[cfg_attr(
    feature = "python",
    pyo3::pyclass(module = "bugbite", frozen, eq, hash, from_py_object, str)
)]
#[derive(
    AsRefStr,
    Display,
    EnumIter,
    EnumString,
    VariantNames,
    DeserializeFromStr,
    SerializeDisplay,
    Debug,
    Default,
    Eq,
    PartialEq,
    Ord,
    PartialOrd,
    Hash,
    Copy,
    Clone,
)]
#[strum(serialize_all = "kebab-case")]
pub enum ServiceKind {
    /// Targets the REST API v1 provided by bugzilla-5.0 and up.
    /// API docs: https://bugzilla.readthedocs.io/en/latest/api/core/v1/
    #[default]
    Bugzilla,

    /// Targets the GitHub REST API version 2022-11-28.
    /// API docs: https://docs.github.com/en/rest/about-the-rest-api
    Github,

    /// Targets the REST API using the JSON format.
    /// API docs: https://www.redmine.org/projects/redmine/wiki/rest_api
    Redmine,
}

/// Service error variants
#[derive(Debug)]
pub enum ServiceError {
    Bugzilla(bugzilla::ServiceError),
    Github(github::ServiceError),
    Redmine(redmine::ServiceError),
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Bugzilla(e) => write!(f, "bugzilla: {e}"),
            Self::Github(e) => write!(f, "github: {e}"),
            Self::Redmine(e) => write!(f, "redmine: {e}"),
        }
    }
}

/// Parse a connection name matching `[a-z][a-z0-9]*(-[a-z0-9]+)*`.
///
/// Consumes only the leading name so callers can embed this in larger
/// grammars. A trailing `-` not followed by `[a-z0-9]` is left unconsumed.
pub fn connection_name<'s>(input: &mut &'s str) -> winnow::Result<&'s str> {
    (
        one_of('a'..='z'),
        take_while(0.., ('a'..='z', '0'..='9')),
        repeat::<_, _, (), _, _>(0.., ('-', take_while(1.., ('a'..='z', '0'..='9')))),
    )
        .take()
        .parse_next(input)
}

/// Validate a full connection name for configuration loading.
///
/// Rejects names that do not match [`connection_name`] across the entire input,
/// as well as `"connection"`, which collides with `BUGBITE_CONNECTION`.
///
/// # Errors
///
/// Returns an error if `s` is not a valid connection name.
pub fn validate_connection_name(s: &str) -> crate::Result<&str> {
    connection_name
        .verify(|name: &str| name != "connection")
        .parse(s)
        .map_err(|_| Error::InvalidValue(format!("invalid connection name: {s:?}")))
}

/// Build the `BUGBITE_<CONNECTION>` environment variable prefix.
///
/// Expects a name accepted by [`validate_connection_name`]; mapping `-` to `_`
/// and uppercasing is 1:1 for valid names.
pub(crate) fn connection_env_prefix(valid_name: &str) -> String {
    format!(
        "BUGBITE_{}",
        valid_name.replace('-', "_").to_ascii_uppercase()
    )
}

#[derive(EnumAsInner, Deserialize, Serialize, Debug, Clone)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Config {
    Bugzilla(bugzilla::Config),
    Github(github::Config),
    Redmine(redmine::Config),
}

impl Merge<ClientParameters> for Config {
    fn merge(&mut self, other: ClientParameters) {
        match self {
            Self::Bugzilla(config) => config.client.merge(other),
            Self::Github(config) => config.client.merge(other),
            Self::Redmine(config) => config.client.merge(other),
        }
    }
}

impl Config {
    pub(super) fn new(kind: ServiceKind, base: &str) -> crate::Result<Self> {
        let service = match kind {
            ServiceKind::Bugzilla => Self::Bugzilla(bugzilla::Config::new(base)?),
            ServiceKind::Github => Self::Github(github::Config::new(base)?),
            ServiceKind::Redmine => Self::Redmine(redmine::Config::new(base)?),
        };

        Ok(service)
    }

    pub fn base_url(&self) -> &Url {
        match self {
            Self::Bugzilla(config) => &config.base,
            Self::Github(config) => &config.base,
            Self::Redmine(config) => &config.base,
        }
    }

    pub fn kind(&self) -> ServiceKind {
        match self {
            Self::Bugzilla(_) => ServiceKind::Bugzilla,
            Self::Github(_) => ServiceKind::Github,
            Self::Redmine(_) => ServiceKind::Redmine,
        }
    }
}

/// Proxy configuration for an HTTP client.
///
/// Deserializes case-insensitively from `"system"` or `"none"`, treating any
/// other string as a proxy URL validated when the client is built.
#[derive(Deserialize, Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(from = "String", into = "String")]
pub enum Proxy {
    /// Inherit proxy settings from environment variables and the OS.
    System,

    /// Disable all proxies, ignoring environment variables and OS settings.
    None,

    /// Route all HTTP and HTTPS traffic through the given proxy URL.
    Url(String),
}

impl From<String> for Proxy {
    fn from(s: String) -> Self {
        let trimmed = s.trim();
        if trimmed.eq_ignore_ascii_case("system") {
            Self::System
        } else if trimmed.eq_ignore_ascii_case("none") {
            Self::None
        } else {
            Self::Url(s)
        }
    }
}

impl From<&str> for Proxy {
    fn from(s: &str) -> Self {
        s.to_owned().into()
    }
}

impl FromStr for Proxy {
    type Err = Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::from(s))
    }
}

impl From<Proxy> for String {
    fn from(proxy: Proxy) -> Self {
        match proxy {
            Proxy::System => "system".to_owned(),
            Proxy::None => "none".to_owned(),
            Proxy::Url(url) => url,
        }
    }
}

/// Configuration parameters for building an HTTP client.
///
/// `None` fields stay unset so layered configs can merge cleanly, falling back
/// to client defaults when still unset.
#[derive(Deserialize, Serialize, Debug, Default, Clone, PartialEq)]
pub struct ClientParameters {
    /// Path to an additional root CA certificate.
    pub certificate: Option<Utf8PathBuf>,

    /// Maximum idle connections kept per host (defaults to `3`).
    pub concurrent: Option<usize>,

    /// Skip TLS certificate verification when `true` (defaults to `false`).
    pub insecure: Option<bool>,

    /// Proxy override; falls back to system and environment settings when unset.
    pub proxy: Option<Proxy>,

    /// Request timeout in seconds (defaults to `30.0`).
    pub timeout: Option<f64>,
}

impl Merge for ClientParameters {
    fn merge(&mut self, other: Self) {
        *self = Self {
            certificate: self.certificate.merge(other.certificate),
            concurrent: self.concurrent.merge(other.concurrent),
            insecure: self.insecure.merge(other.insecure),
            proxy: self.proxy.merge(other.proxy),
            timeout: self.timeout.merge(other.timeout),
        }
    }
}

impl ClientParameters {
    fn build(&self) -> crate::Result<reqwest::Client> {
        let mut builder = crate::tls::client_builder()
            // TODO: switch to cookie_provider() once cookie (de)serialization is supported
            .cookie_store(true)
            .danger_accept_invalid_certs(self.insecure.unwrap_or_default())
            .hickory_dns(true)
            .pool_max_idle_per_host(self.concurrent.unwrap_or(3))
            .timeout(Duration::from_secs_f64(self.timeout.unwrap_or(30.0)))
            .user_agent(USER_AGENT);

        match &self.proxy {
            None | Some(Proxy::System) => {}
            Some(Proxy::None) => {
                builder = builder.no_proxy();
            }
            Some(Proxy::Url(proxy)) => {
                let proxy = reqwest::Proxy::all(proxy)
                    .map_err(|_| Error::InvalidValue(format!("invalid proxy URL: {proxy}")))?;
                builder = builder.proxy(proxy);
            }
        }

        if let Some(path) = &self.certificate {
            let data = fs::read(path).map_err(|e| {
                Error::InvalidValue(format!("failed reading certificate: {path}: {e}"))
            })?;
            let cert = reqwest::tls::Certificate::from_pem(&data)
                .map_err(|e| Error::InvalidValue(format!("invalid certificate: {path}: {e}")))?;
            builder = builder.add_root_certificate(cert);
        }

        builder
            .build()
            .map_err(|e| Error::InvalidValue(format!("failed creating client: {e}")))
    }
}

/// Service authentication information.
#[derive(Deserialize, Serialize, Debug, Default, Clone, PartialEq)]
pub struct Authentication {
    /// API key
    pub key: Option<String>,
    pub user: Option<String>,
    pub password: Option<String>,
}

impl Authentication {
    /// Load authentication fields from `<PREFIX>_*` environment variables.
    pub fn from_env(prefix: &str) -> crate::Result<Self> {
        let auth = config::Config::builder()
            .add_source(config::Environment::with_prefix(prefix).ignore_empty(true))
            .build()?
            .try_deserialize()?;
        Ok(auth)
    }

    /// Populate unset fields from `BUGBITE_<NAME>_*` and `BUGBITE_<SERVICE>_*` env vars.
    pub fn merge_env(&mut self, service: ServiceKind, name: Option<&str>) -> crate::Result<()> {
        if let Some(value) = name {
            let conn = value.to_ascii_uppercase().replace(['-', '.'], "_");
            self.merge(Self::from_env(&format!("BUGBITE_{conn}"))?);
        }

        let service = service.as_ref().to_ascii_uppercase().replace('-', "_");
        self.merge(Self::from_env(&format!("BUGBITE_{service}"))?);

        Ok(())
    }
}

impl Merge for Authentication {
    fn merge(&mut self, other: Self) {
        self.key = self.key.take().or(other.key);
        self.user = self.user.take().or(other.user);
        self.password = self.password.take().or(other.password);
    }
}
