use std::time::Duration;
use std::{fmt, fs};

use camino::Utf8PathBuf;
use enum_as_inner::EnumAsInner;
use serde::{Deserialize, Serialize};
use serde_with::{DeserializeFromStr, SerializeDisplay};
use strum::{AsRefStr, Display, EnumIter, EnumString, VariantNames};
use url::Url;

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

/// Validate a connection name, returning an error if invalid.
///
/// Valid names are non-empty, consist only of ASCII alphanumerics, `-`, `_`,
/// or `.`, and are not `.` or `..`.
pub(crate) fn validate_connection_name(s: &str) -> crate::Result<()> {
    let valid = !s.is_empty()
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));

    if valid {
        Ok(())
    } else {
        Err(Error::InvalidValue(format!(
            "invalid connection name: {s:?}"
        )))
    }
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

#[derive(Deserialize, Serialize, Debug, Default, Clone, PartialEq)]
pub struct ClientParameters {
    pub certificate: Option<Utf8PathBuf>,
    pub concurrent: Option<usize>,
    pub insecure: Option<bool>,
    pub proxy: Option<String>,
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

        if let Some(proxy) = &self.proxy {
            let proxy = reqwest::Proxy::all(proxy)
                .map_err(|_| Error::InvalidValue(format!("invalid proxy URL: {proxy}")))?;
            builder = builder.proxy(proxy);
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
