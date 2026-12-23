use std::collections::HashSet;
use std::fmt;
use std::str::{self, FromStr};
use std::sync::{Arc, LazyLock};

use indexmap::IndexSet;
use reqwest::RequestBuilder;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_with::{DeserializeFromStr, SerializeDisplay, skip_serializing_none};
use strum::{Display, EnumIter, EnumString, IntoEnumIterator, VariantNames};
use url::Url;

use crate::Error;
use crate::serde::{default_usize, is_usize};
use crate::traits::{Api, JsonResponse, Merge, ParseResponse, WebService};

pub use super::Authentication;
use super::{AuthCache, ClientParameters, ServiceKind};

mod objects;
#[cfg(feature = "output")]
mod output;
mod request;

pub use objects::*;
pub use request::{
    attachment, comment, create, fields, get, history, search, update, user, version,
};

/// Common default values used for unset fields.
pub(crate) static UNSET_VALUES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    ["", "-", "--", "---", "unspecified", "Unspecified"]
        .into_iter()
        .collect()
});

/// Default size of Bugzilla's max search results.
const DEFAULT_MAX_SEARCH_RESULTS: usize = 10000;

// TODO: improve API for setting user info on config creation
/// Bugzilla service config.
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

    /// Maximum number of results that can be returned by a search request.
    #[serde(
        default = "default_usize::<DEFAULT_MAX_SEARCH_RESULTS>",
        skip_serializing_if = "is_usize::<DEFAULT_MAX_SEARCH_RESULTS>"
    )]
    pub max_search_results: usize,
}

impl Config {
    /// Create a new Bugzilla service config.
    pub fn new(base: &str) -> crate::Result<Self> {
        let base = base.trim_end_matches('/');
        let base = Url::parse(&format!("{base}/"))
            .map_err(|e| Error::InvalidValue(format!("invalid URL: {base}: {e}")))?;

        Ok(Self {
            base,
            name: Default::default(),
            auth: Default::default(),
            client: Default::default(),
            max_search_results: DEFAULT_MAX_SEARCH_RESULTS,
        })
    }
}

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
    pub fn build(self) -> crate::Result<Bugzilla> {
        self.config
            .name
            .as_deref()
            .map(super::validate_connection_name)
            .transpose()?;
        let client = self.config.client.build()?;

        Ok(Bugzilla(Arc::new(Service {
            config: self.config,
            client,
            _cache: Default::default(),
            auth: Default::default(),
        })))
    }
}

#[derive(Debug, Clone)]
pub struct Bugzilla(Arc<Service>);

impl TryFrom<Config> for Bugzilla {
    type Error = Error;

    fn try_from(config: Config) -> crate::Result<Self> {
        let builder = ServiceBuilder { config };
        builder.build()
    }
}

impl PartialEq for Bugzilla {
    fn eq(&self, other: &Self) -> bool {
        self.config() == other.config()
    }
}

impl fmt::Display for Bugzilla {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} -- {}", self.kind(), self.base_url())
    }
}

impl Bugzilla {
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
            .get_kind(ServiceKind::Bugzilla, name)?
            .into_bugzilla()
            .unwrap();
        Ok(ServiceBuilder { config })
    }

    /// Return the service config.
    pub fn config(&self) -> &Config {
        &self.0.config
    }

    /// Return the service client.
    pub fn client(&self) -> &reqwest::Client {
        &self.0.client
    }

    /// Return the website URL for an item ID.
    pub fn item_url<I: fmt::Display>(&self, id: I) -> String {
        let base = self.base_url().as_str().trim_end_matches('/');
        format!("{base}/show_bug.cgi?id={id}")
    }

    /// Substitute user alias for matching value.
    // TODO: support pulling aliases from the config?
    fn replace_user_alias<'a>(&'a self, value: &'a str) -> &'a str {
        if value == "@me" {
            self.config().auth.user.as_deref().unwrap_or(value)
        } else {
            value
        }
    }
}

/// Bugzilla REST API error response.
#[derive(Deserialize, Debug)]
pub struct ServiceError {
    pub message: String,
    pub code: i32,
}

impl From<ServiceError> for Error {
    fn from(value: ServiceError) -> Self {
        Self::Service(super::ServiceError::Bugzilla(value))
    }
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl JsonResponse for Bugzilla {}

impl ParseResponse for Bugzilla {
    type ServiceError = ServiceError;

    async fn parse_response<T>(&self, response: reqwest::Response) -> crate::Result<T>
    where
        T: DeserializeOwned,
    {
        self.parse_json(response).await
    }
}

impl WebService for Bugzilla {
    const API_VERSION: &'static str = "v1";

    fn inject_auth(
        &self,
        request: RequestBuilder,
        required: bool,
    ) -> crate::Result<RequestBuilder> {
        let auth = &self.config().auth;
        if let Some(key) = auth.resolve_key(&self.0.auth)? {
            Ok(request.query(&[("Bugzilla_api_key", key)]))
        } else if let Some(user) = &auth.user
            && let Some(pass) = auth.resolve_password(&self.0.auth)?
        {
            Ok(request.query(&[
                ("Bugzilla_login", user.as_str()),
                ("Bugzilla_password", pass),
            ]))
        } else if !required {
            Ok(request)
        } else {
            Err(Error::Auth)
        }
    }
}

impl Bugzilla {
    /// Return the base URL for the service.
    pub fn base_url(&self) -> &Url {
        &self.0.config.base
    }

    /// Return the service variant.
    pub fn kind(&self) -> ServiceKind {
        ServiceKind::Bugzilla
    }

    /// Return the name of the connection if it exists.
    pub fn name(&self) -> Option<&str> {
        self.0.config.name.as_deref()
    }
}

/// Attribute sets that can be used for search filtering.
#[derive(EnumIter, VariantNames, SerializeDisplay, Debug, Eq, PartialEq, Hash, Clone, Copy)]
pub enum GroupField {
    /// All possible fields
    All,

    /// All default fields
    Default,

    /// All extra fields
    Extra,

    /// All custom fields
    Custom,
}

impl From<GroupField> for FilterField {
    fn from(value: GroupField) -> Self {
        Self::Group(value)
    }
}

impl FromStr for GroupField {
    type Err = Error;

    fn from_str(s: &str) -> crate::Result<Self> {
        match s {
            "@all" => Ok(Self::All),
            "@default" => Ok(Self::Default),
            "@extra" => Ok(Self::Extra),
            "@custom" => Ok(Self::Custom),
            _ => Err(Error::InvalidValue(format!("invalid group field: {s}"))),
        }
    }
}

impl fmt::Display for GroupField {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let value = match self {
            Self::All => "@all",
            Self::Default => "@default",
            Self::Extra => "@extra",
            Self::Custom => "@custom",
        };

        value.fmt(f)
    }
}

impl Api for GroupField {
    fn api(&self) -> String {
        let value = match self {
            Self::All => "_all",
            Self::Default => "_default",
            Self::Extra => "_extra",
            Self::Custom => "_custom",
        };
        value.to_string()
    }
}

/// Bug attributes.
///
/// They can be used for search filtering or output customization, for example a search
/// query can return data for the single, requested field or when rendering bugs for
/// output a single, selected field can be shown.
#[derive(
    Display,
    EnumIter,
    EnumString,
    VariantNames,
    DeserializeFromStr,
    SerializeDisplay,
    Debug,
    Eq,
    PartialEq,
    Hash,
    Clone,
    Copy,
)]
#[strum(serialize_all = "kebab-case")]
pub enum BugField {
    /// Unique aliases for the bug.
    Alias,

    /// User the bug is assigned to.
    Assignee,

    /// Bugs that are blocked by this bug.
    Blocks,

    /// Users in the CC list.
    Cc,

    /// Name of the bug component.
    Component,

    /// Time when the bug was created.
    Created,

    /// User who created the bug.
    Creator,

    /// Bug completion date.
    Deadline,

    /// Dependencies of the bug.
    Depends,

    /// Bug ID that this bug is a duplicate of.
    DuplicateOf,

    /// Flags set for the bug,
    Flags,

    /// Unique ID of the bug,
    Id,

    /// Keywords of the bug,
    Keywords,

    /// Operating system of the bug,
    Os,

    /// Platform of the bug,
    Platform,

    /// Priority of the bug,
    Priority,

    /// Product of the bug,
    Product,

    /// User who is the QA contact.
    Qa,

    /// Current resolution of the bug,
    Resolution,

    /// URLs to external trackers.
    SeeAlso,

    /// Current severity of the bug,
    Severity,

    /// Current status of the bug,
    Status,

    /// Summary of the bug,
    Summary,

    /// Tags set for the bug,
    Tags,

    /// Target milestone of the bug,
    Target,

    /// Time when the bug was last updated.
    Updated,

    /// URL related to the bug.
    Url,

    /// Version of the bug,
    Version,

    /// Whiteboard of the bug,
    Whiteboard,
}

impl From<BugField> for FilterField {
    fn from(value: BugField) -> Self {
        Self::Bug(value)
    }
}

impl Api for BugField {
    fn api(&self) -> String {
        let value = match self {
            Self::Alias => "alias",
            Self::Assignee => "assigned_to",
            Self::Blocks => "blocks",
            Self::Cc => "cc",
            Self::Component => "component",
            Self::Created => "creation_time",
            Self::Creator => "creator",
            Self::Deadline => "deadline",
            Self::Depends => "depends_on",
            Self::DuplicateOf => "dupe_of",
            Self::Flags => "flags",
            Self::Id => "id",
            Self::Keywords => "keywords",
            Self::Os => "op_sys",
            Self::Platform => "platform",
            Self::Priority => "priority",
            Self::Product => "product",
            Self::Qa => "qa_contact",
            Self::Resolution => "resolution",
            Self::SeeAlso => "see_also",
            Self::Severity => "severity",
            Self::Status => "status",
            Self::Summary => "summary",
            Self::Tags => "tags",
            Self::Target => "target_milestone",
            Self::Url => "url",
            Self::Updated => "last_change_time",
            Self::Version => "version",
            Self::Whiteboard => "whiteboard",
        };
        value.to_string()
    }
}

/// All possible fields that can be used for search filtering.
#[derive(DeserializeFromStr, SerializeDisplay, Debug, Eq, PartialEq, Hash, Clone, Copy)]
pub enum FilterField {
    Bug(BugField),
    Group(GroupField),
}

impl FilterField {
    /// Return an iterator over all FilterField variants.
    pub fn iter() -> impl Iterator<Item = Self> {
        BugField::iter()
            .map(Self::Bug)
            .chain(GroupField::iter().map(Self::Group))
    }
}

impl fmt::Display for FilterField {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Bug(value) => value.fmt(f),
            Self::Group(value) => value.fmt(f),
        }
    }
}

impl FromStr for FilterField {
    type Err = Error;

    fn from_str(s: &str) -> crate::Result<Self> {
        if let Ok(value) = BugField::from_str(s) {
            Ok(Self::Bug(value))
        } else if let Ok(value) = GroupField::from_str(s) {
            Ok(Self::Group(value))
        } else {
            Err(Error::InvalidValue(format!("invalid filter field: {s}")))
        }
    }
}

impl Api for FilterField {
    fn api(&self) -> String {
        match self {
            Self::Bug(value) => value.api(),
            Self::Group(value) => value.api(),
        }
    }
}

#[derive(Deserialize, Serialize, Debug, Default, PartialEq)]
pub struct ServiceCache {
    fields: IndexSet<BugzillaField>,
    custom_fields: IndexSet<BugzillaField>,
}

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
                matchers::query_param("Bugzilla_api_key", "generated"),
                200,
                TESTDATA_PATH.join("bugzilla/get/single-bug.json"),
            )
            .await;

        // generated key is injected into requests
        let service = Bugzilla::builder(server.uri())
            .unwrap()
            .key_command("echo generated")
            .build()
            .unwrap();
        service.get([1]).send().await.unwrap();

        // command failures are propagated
        let service = Bugzilla::builder(server.uri())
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
                matchers::query_param("Bugzilla_password", "generated"),
                200,
                TESTDATA_PATH.join("bugzilla/get/single-bug.json"),
            )
            .await;

        // generated password is injected into requests
        let service = Bugzilla::builder(server.uri())
            .unwrap()
            .user("user")
            .password_command("echo generated")
            .build()
            .unwrap();
        service.get([1]).send().await.unwrap();

        // command failures are propagated
        let service = Bugzilla::builder(server.uri())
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
            .respond(200, TESTDATA_PATH.join("bugzilla/get/single-bug.json"))
            .await;
        let service = Bugzilla::builder(server.uri())
            .unwrap()
            .password_command("exit 1")
            .build()
            .unwrap();
        service.get([1]).send().await.unwrap();
    }
}
