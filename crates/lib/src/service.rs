use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;
use std::{fmt, fs};

use enum_as_inner::EnumAsInner;
use serde::{Deserialize, Serialize};
use serde_with::{DeserializeFromStr, SerializeDisplay, skip_serializing_none};
use strum::{AsRefStr, Display, EnumIter, EnumString, IntoStaticStr, VariantNames};
use url::Url;
use winnow::combinator::repeat;
use winnow::prelude::*;
use winnow::token::{one_of, take_while};

use crate::Error;
use crate::traits::Merge;
use crate::utils::config_dir;

pub mod bugzilla;
pub mod github;
pub mod redmine;

static USER_AGENT: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));

/// Supported service variants
#[derive(
    AsRefStr,
    Display,
    EnumIter,
    EnumString,
    IntoStaticStr,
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
    /// API docs: <https://bugzilla.readthedocs.io/en/latest/api/core/v1/>
    #[default]
    Bugzilla,

    /// Targets the GitHub REST API version 2022-11-28.
    /// API docs: <https://docs.github.com/en/rest/about-the-rest-api>
    Github,

    /// Targets the REST API using the JSON format.
    /// API docs: <https://www.redmine.org/projects/redmine/wiki/rest_api>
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

#[derive(EnumAsInner, Deserialize, Serialize, Debug, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Config {
    Bugzilla(bugzilla::Config),
    Github(github::Config),
    Redmine(redmine::Config),
}

impl Config {
    pub(crate) fn new(kind: ServiceKind, base: &str) -> crate::Result<Self> {
        let service = match kind {
            ServiceKind::Bugzilla => Self::Bugzilla(bugzilla::Config::new(base)?),
            ServiceKind::Github => Self::Github(github::Config::new(base)?),
            ServiceKind::Redmine => Self::Redmine(redmine::Config::new(base)?),
        };

        Ok(service)
    }

    /// Resolve relative paths against a given config directory.
    pub(crate) fn resolve(&mut self, dir: Option<&Path>) -> crate::Result<()> {
        match self {
            Self::Bugzilla(config) => config.client.resolve(dir),
            Self::Github(config) => config.client.resolve(dir),
            Self::Redmine(config) => config.client.resolve(dir),
        }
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

    /// Set the connection name of the config.
    pub(crate) fn set_name(&mut self, name: &str) {
        match self {
            Self::Bugzilla(config) => config.name = Some(name.into()),
            Self::Github(config) => config.name = Some(name.into()),
            Self::Redmine(config) => config.name = Some(name.into()),
        }
    }
}

/// Build a service instance from its builder.
pub trait ServiceBuild: Sized {
    type Service;

    /// Consume the builder and construct the service.
    fn build(self) -> crate::Result<Self::Service>;
}

/// Proxy configuration for an HTTP client.
///
/// Deserializes case-insensitively from `"system"` or `"none"`, treating any
/// other string as a proxy URL validated when the client is built.
#[derive(
    Display, EnumString, DeserializeFromStr, SerializeDisplay, Debug, Clone, PartialEq, Eq,
)]
#[strum(ascii_case_insensitive, serialize_all = "kebab-case")]
pub enum Proxy {
    /// Inherit proxy settings from environment variables and the OS.
    System,

    /// Disable all proxies, ignoring environment variables and OS settings.
    None,

    /// Route all HTTP and HTTPS traffic through the given proxy URL.
    #[strum(default, to_string = "{0}")]
    Url(String),
}

/// Configuration parameters for building an HTTP client.
#[skip_serializing_none]
#[derive(Deserialize, Serialize, Debug, Default, Clone, PartialEq)]
pub struct ClientParameters {
    /// Path to a custom root certificate.
    pub certificate: Option<PathBuf>,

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
    /// Resolve relative paths against a given config directory.
    pub(crate) fn resolve(&mut self, dir: Option<&Path>) -> crate::Result<()> {
        if let Some(path) = &self.certificate
            && path.is_relative()
        {
            let Some(config_dir) = dir else {
                return Err(Error::InvalidValue(format!(
                    "cannot find relative certificate: {}",
                    path.display()
                )));
            };
            self.certificate = Some(config_dir.join("certificates").join(path));
        }

        Ok(())
    }

    fn build(&self) -> crate::Result<reqwest::Client> {
        let mut builder = crate::tls::client_builder()
            // TODO: switch to cookie_provider() once cookie (de)serialization is supported
            .cookie_store(true)
            .danger_accept_invalid_certs(self.insecure.unwrap_or_default())
            .hickory_dns(true)
            .pool_max_idle_per_host(self.concurrent.unwrap_or(3))
            .timeout(Duration::from_secs_f64(self.timeout.unwrap_or(30.0)))
            .user_agent(USER_AGENT);

        // configure proxy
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

        // load certificates
        if let Some(path) = &self.certificate {
            // support relative paths from config directory if it exists
            let cert_path = if path.is_relative() {
                let Some(config_dir) = config_dir()? else {
                    return Err(Error::InvalidValue(format!(
                        "cannot find relative certificate: {}",
                        path.display()
                    )));
                };
                config_dir.join("certificates").join(path)
            } else {
                path.clone()
            };

            let data = fs::read(&cert_path).map_err(|e| {
                Error::InvalidValue(format!(
                    "failed reading certificate: {}: {e}",
                    cert_path.display()
                ))
            })?;

            let certs = reqwest::tls::Certificate::from_pem_bundle(&data)
                .or_else(|_| reqwest::tls::Certificate::from_der(&data).map(|c| vec![c]))
                .map_err(|e| {
                    Error::InvalidValue(format!(
                        "invalid certificate: {}: {e}",
                        cert_path.display()
                    ))
                })?;

            if certs.is_empty() {
                return Err(Error::InvalidValue(format!(
                    "no certificates found in: {}",
                    cert_path.display()
                )));
            }

            for cert in certs {
                builder = builder.add_root_certificate(cert);
            }
        }

        builder
            .build()
            .map_err(|e| Error::InvalidValue(format!("failed creating client: {e}")))
    }
}

/// Service authentication information.
#[skip_serializing_none]
#[derive(Deserialize, Serialize, Debug, Default, Clone, PartialEq)]
pub struct Authentication {
    /// API key or personal access token.
    pub key: Option<String>,
    /// Shell command whose output is used as the API key when `key` is unset.
    pub key_command: Option<String>,
    pub user: Option<String>,
    pub password: Option<String>,
    /// Shell command whose output is used as the password when `password` is unset.
    pub password_command: Option<String>,
}

/// Command output cached as a secret or the error from running the command.
type CachedSecret = OnceLock<Result<String, String>>;

/// Authentication secrets generated by running configured commands.
#[derive(Debug, Default)]
pub(crate) struct AuthCache {
    key: CachedSecret,
    password: CachedSecret,
}

impl Authentication {
    /// Return the API key, running `key_command` to generate it if required.
    pub(crate) fn resolve_key<'a>(
        &'a self,
        cache: &'a AuthCache,
    ) -> crate::Result<Option<&'a str>> {
        resolve_secret(self.key.as_deref(), self.key_command.as_deref(), &cache.key)
    }

    /// Return the password, running `password_command` to generate it if required.
    pub(crate) fn resolve_password<'a>(
        &'a self,
        cache: &'a AuthCache,
    ) -> crate::Result<Option<&'a str>> {
        resolve_secret(
            self.password.as_deref(),
            self.password_command.as_deref(),
            &cache.password,
        )
    }

    /// Load authentication fields from `<PREFIX>_*` environment variables.
    fn from_env(prefix: &str) -> Self {
        ::config::Config::builder()
            .add_source(::config::Environment::with_prefix(prefix).ignore_empty(true))
            .build()
            .and_then(|c| c.try_deserialize())
            .expect("failed deserializing authentication from env")
    }

    /// Populate unset fields from `BUGBITE_<CONNECTION>_*` env vars.
    pub(crate) fn merge_env(&mut self, name: Option<&str>) {
        let auth = if let Some(value) = name {
            let conn = value.to_ascii_uppercase().replace(['-', '.'], "_");
            Self::from_env(&format!("BUGBITE_{conn}"))
        } else {
            Self::from_env("BUGBITE_CONNECTION")
        };

        self.merge(auth);
    }

    /// Return true if the service has locally configured authentication credentials.
    pub fn is_authenticated(&self) -> bool {
        self.user.is_some()
            && ((self.key.is_some() || self.key_command.is_some())
                || (self.password.is_some() || self.password_command.is_some()))
    }
}

impl Merge for Authentication {
    fn merge(&mut self, other: Self) {
        self.key = self.key.take().or(other.key);
        self.key_command = self.key_command.take().or(other.key_command);
        self.user = self.user.take().or(other.user);
        self.password = self.password.take().or(other.password);
        self.password_command = self.password_command.take().or(other.password_command);
    }
}

/// Return a static secret if set, otherwise generate one by running a command.
///
/// The command's result, including failure, is cached so it runs at most once.
fn resolve_secret<'a>(
    value: Option<&'a str>,
    command: Option<&str>,
    cache: &'a CachedSecret,
) -> crate::Result<Option<&'a str>> {
    match (value, command) {
        (Some(value), _) => Ok(Some(value)),
        (None, Some(command)) => match cache.get_or_init(|| run_auth_command(command)) {
            Ok(value) => Ok(Some(value)),
            Err(e) => Err(Error::Config(e.clone())),
        },
        (None, None) => Ok(None),
    }
}

/// Run a shell command and return the first line of its output as a secret.
///
/// Similar to msmtp's `passwordeval`, except only the first line is used. stdin
/// is closed and stderr is inherited, so prompts must go through the terminal
/// (e.g. pinentry).
fn run_auth_command(command: &str) -> Result<String, String> {
    let (shell, flag) = if cfg!(windows) {
        ("cmd", "/C")
    } else {
        ("sh", "-c")
    };

    let output = Command::new(shell)
        .args([flag, command])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("failed running auth command: {command}: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "auth command failed ({}): {command}",
            output.status
        ));
    }

    let stdout = String::from_utf8(output.stdout)
        .map_err(|_| format!("auth command output is not UTF-8: {command}"))?;
    let Some(secret) = stdout.lines().next().filter(|s| !s.is_empty()) else {
        return Err(format!(
            "auth command output starts with an empty line: {command}"
        ));
    };

    Ok(secret.to_string())
}

/// Implement common service builder methods for a service builder type.
#[macro_export]
macro_rules! service_builder {
    ($builder:ident, $config:ident, $service:ident) => {
        #[derive(Debug)]
        pub struct $builder {
            config: $config,
        }

        impl $crate::service::ServiceBuild for $builder {
            type Service = $service;

            fn build(self) -> $crate::Result<Self::Service> {
                $builder::build(self)
            }
        }

        impl $builder {
            fn new(config: $config) -> Self {
                Self { config }
            }

            /// Set the connection name for the service.
            pub fn name(mut self, name: &str) -> Self {
                self.config.name = Some(name.to_string());
                self
            }

            /// Conditionally set the connection name for the service.
            pub fn maybe_name<S: AsRef<str>>(self, name: Option<S>) -> Self {
                match name {
                    Some(name) => self.name(name.as_ref()),
                    None => self,
                }
            }

            /// Set the authentication parameters for the service.
            pub fn auth(mut self, value: Authentication) -> Self {
                self.config.auth.merge(value);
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

            /// Conditionally set the user for the service.
            pub fn maybe_user<S: AsRef<str>>(self, value: Option<S>) -> Self {
                match value {
                    Some(value) => self.user(value.as_ref()),
                    None => self,
                }
            }

            /// Set the user's password for the service.
            pub fn password(mut self, value: &str) -> Self {
                self.config.auth.password = Some(value.to_string());
                self
            }

            /// Conditionally set the user's password for the service.
            pub fn maybe_password<S: AsRef<str>>(self, value: Option<S>) -> Self {
                match value {
                    Some(value) => self.password(value.as_ref()),
                    None => self,
                }
            }

            /// Set the API key for the service.
            pub fn key(mut self, value: &str) -> Self {
                self.config.auth.key = Some(value.to_string());
                self
            }

            /// Conditionally set the API key for the service.
            pub fn maybe_key<S: AsRef<str>>(self, value: Option<S>) -> Self {
                match value {
                    Some(value) => self.key(value.as_ref()),
                    None => self,
                }
            }

            /// Set the shell command used to generate the API key for the service.
            pub fn key_command(mut self, value: &str) -> Self {
                self.config.auth.key_command = Some(value.to_string());
                self
            }

            /// Conditionally set the shell command used to generate the API key for the service.
            pub fn maybe_key_command<S: AsRef<str>>(self, value: Option<S>) -> Self {
                match value {
                    Some(value) => self.key_command(value.as_ref()),
                    None => self,
                }
            }

            /// Set the shell command used to generate the user's password for the service.
            pub fn password_command(mut self, value: &str) -> Self {
                self.config.auth.password_command = Some(value.to_string());
                self
            }

            /// Conditionally set the shell command used to generate the user's password for the service.
            pub fn maybe_password_command<S: AsRef<str>>(self, value: Option<S>) -> Self {
                match value {
                    Some(value) => self.password_command(value.as_ref()),
                    None => self,
                }
            }

            /// Populate unset authentication fields from environment variables.
            pub fn from_env(mut self) -> Self {
                self.config.auth.merge_env(self.config.name.as_deref());
                self
            }

            /// Create a new service.
            pub fn build(self) -> $crate::Result<$service> {
                self.config
                    .name
                    .as_deref()
                    .map(super::validate_connection_name)
                    .transpose()?;
                let client = self.config.client.build()?;

                let cache = $crate::cache::ServiceCache::new(
                    self.config.kind(),
                    self.config.name.as_deref(),
                )?;

                Ok($service(Arc::new(Service {
                    config: self.config,
                    client,
                    cache,
                    auth: Default::default(),
                })))
            }
        }
    };
}
use service_builder;

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn resolve_secret() {
        // nothing configured
        let cache = CachedSecret::new();
        assert!(super::resolve_secret(None, None, &cache).unwrap().is_none());

        // static value takes precedence over the command
        let cache = CachedSecret::new();
        let value = super::resolve_secret(Some("static"), Some("exit 1"), &cache);
        assert_eq!(value.unwrap(), Some("static"));
        assert!(cache.get().is_none());

        // generated value uses only the first line of output
        let cache = CachedSecret::new();
        let command = Some("printf 'generated\\nignored\\n'");
        let value = super::resolve_secret(None, command, &cache);
        assert_eq!(value.unwrap(), Some("generated"));

        // cached value is reused without rerunning the command
        let value = super::resolve_secret(None, Some("exit 1"), &cache);
        assert_eq!(value.unwrap(), Some("generated"));

        // command failures
        for (cmd, err) in [
            ("exit 1", "auth command failed"),
            ("true", "empty line"),
            ("printf '\\nignored\\n'", "empty line"),
            ("printf '\\377\\n'", "not UTF-8"),
        ] {
            let cache = CachedSecret::new();
            let value = super::resolve_secret(None, Some(cmd), &cache);
            assert!(value.unwrap_err().to_string().contains(err), "{cmd}");
        }

        // cached failure is returned without rerunning the command
        let cache = CachedSecret::new();
        assert!(super::resolve_secret(None, Some("exit 1"), &cache).is_err());
        assert!(super::resolve_secret(None, Some("echo key"), &cache).is_err());
    }
}
