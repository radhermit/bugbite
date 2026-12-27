use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use include_dir::{Dir, include_dir};
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::Error;
use crate::service::{self, ClientParameters, ServiceBuild, ServiceKind};
use crate::utils::config_dir;

/// Bundled service data.
static BUNDLED_SERVICES: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/services");

/// Builder for a [`Config`].
#[derive(Debug, Default)]
pub struct ConfigBuilder {
    dir: Option<PathBuf>,
    bundled: bool,
    env: bool,
    paths: Vec<PathBuf>,
}

impl ConfigBuilder {
    /// Set a custom directory to load the config and services from.
    pub fn dir<P: AsRef<Path>>(mut self, path: P) -> Self {
        let path = path.as_ref();

        // register custom services to be loaded if they exist
        let services_dir = path.join("services");
        if services_dir.exists() {
            self.paths.push(services_dir);
        }

        self.dir = Some(path.into());
        self
    }

    /// Conditionally set a custom path for the config directory.
    pub fn maybe_dir<P: AsRef<Path>>(self, path: Option<P>) -> Self {
        match path {
            Some(path) => self.dir(path),
            None => self,
        }
    }

    /// Include bundled service definitions.
    pub fn bundled(mut self, enabled: bool) -> Self {
        self.bundled = enabled;
        self
    }

    /// Conditionally include bundled service definitions.
    pub fn maybe_bundled(self, enabled: Option<bool>) -> Self {
        match enabled {
            Some(enabled) => self.bundled(enabled),
            None => self,
        }
    }

    /// Apply `BUGBITE_*` environment overrides.
    pub fn env(mut self, enabled: bool) -> Self {
        self.env = enabled;
        self
    }

    /// Conditionally apply environment overrides.
    pub fn maybe_env(self, enabled: Option<bool>) -> Self {
        match enabled {
            Some(enabled) => self.env(enabled),
            None => self,
        }
    }

    /// Layer an additional service file or directory after `dir/services`.
    pub fn load<P: Into<PathBuf>>(mut self, path: P) -> Self {
        self.paths.push(path.into());
        self
    }

    /// Build the [`Config`].
    pub fn build(self) -> crate::Result<Config> {
        let mut builder = config::Config::builder();

        // load from the custom config directory
        if let Some(dir) = &self.dir {
            let path = dir.join("bugbite.toml");
            builder = builder.add_source(config::File::from(path.as_path()).required(false));
        }

        // overlay BUGBITE_* environment variables
        if self.env {
            builder = builder.add_source(Config::env_source("BUGBITE"));
        }

        // create the config
        let mut config: Config = builder
            .build()
            .and_then(|c| c.try_deserialize())
            .map_err(|e| Error::Config(format!("failed loading bugbite config: {e}")))?;

        config.use_env = self.env;
        config.dir = self.dir;

        // load bundled services
        if self.bundled {
            config.load_bundled();
        }

        // load custom services
        for path in self.paths {
            config.load(path)?;
        }

        Ok(config)
    }
}

/// Bugbite config support.
#[derive(Deserialize, Serialize, Debug, Default)]
pub struct Config {
    /// Default connection.
    pub connection: Option<String>,
    /// Default service variant.
    pub service: Option<ServiceKind>,

    /// Default client parameters.
    #[serde(flatten)]
    pub client: ClientParameters,

    /// Registered service connections.
    #[serde(skip)]
    services: BTreeMap<String, service::Config>,

    /// Flag to control loading settings from the environment.
    #[serde(skip)]
    use_env: bool,

    /// Configuration directory.
    #[serde(skip)]
    pub(crate) dir: Option<PathBuf>,
}

impl Config {
    /// Create a new Config.
    pub fn new() -> Self {
        Self::default()
    }

    /// Start building a [`Config`].
    pub fn builder() -> ConfigBuilder {
        ConfigBuilder::default()
    }

    /// Load config from the user config directory, bundled services, and `BUGBITE_*` environment.
    pub fn from_env() -> crate::Result<Self> {
        let mut builder = Self::builder().bundled(true).env(true);
        if let Some(dir) = config_dir()? {
            builder = builder.dir(dir);
        }
        builder.build()
    }

    /// Load the bundled service definitions into this configuration.
    fn load_bundled(&mut self) -> &mut Self {
        for f in BUNDLED_SERVICES.files() {
            let mut services = toml::from_str(
                f.contents_utf8()
                    .expect("bundled service TOML must be UTF-8"),
            )
            .expect("bundled service TOML must be valid");
            self.services.append(&mut services);
        }

        // set connection names in configs
        for (name, config) in &mut self.services {
            config.set_name(name);
        }

        self
    }

    /// Build an environment source for `prefix` using `_` after the prefix and `__` for nesting.
    ///
    /// Empty values are ignored so unset-like CI variables do not clobber lower layers;
    /// `try_parsing` is enabled so typed fields (booleans, integers) deserialize.
    fn env_source(prefix: &str) -> config::Environment {
        config::Environment::with_prefix(prefix)
            .prefix_separator("_")
            .separator("__")
            .try_parsing(true)
            .ignore_empty(true)
    }

    /// Load connections from a file or recursively from `*.toml` files in a directory.
    ///
    /// If a connection with the same name already exists with the same service type,
    /// the file's settings are layered on top so only differing fields need to be
    /// specified. Changing the service `type` replaces the existing entry instead.
    pub fn load<P: AsRef<Path>>(&mut self, path: P) -> crate::Result<&mut Self> {
        let path = path.as_ref();
        let path_is_dir = path.is_dir();

        for entry in WalkDir::new(path).follow_links(true).sort_by_file_name() {
            let entry = entry.map_err(|e| Error::Config(format!("{}: {e}", path.display())))?;
            let file = entry.path();
            if !entry.file_type().is_file() || file.extension().is_none_or(|ext| ext != "toml") {
                if path_is_dir {
                    continue;
                } else {
                    return Err(Error::Config(format!(
                        "invalid connection file: {}",
                        path.display()
                    )));
                }
            }

            let content = fs::read_to_string(file)
                .map_err(|e| Error::Config(format!("{}: {e}", file.display())))?;
            let table: toml::Table = toml::from_str(&content)
                .map_err(|e| Error::Config(format!("{}: {e}", file.display())))?;

            for (name, value) in table {
                // TODO: drop this error handling at some point
                let toml::Value::Table(fields) = value else {
                    return Err(Error::Config(format!(
                        "{}: legacy flat service config; move `name = \"<connection>\"` into a `[<connection>]` table header",
                        file.display()
                    )));
                };

                service::validate_connection_name(&name)?;
                let err = |e| Error::Config(format!("{} [{name}]: {e}", file.display()));
                let mut builder = config::Config::builder();

                // use settings from existing connection with matching service variant
                if let Some(existing) = self.services.get(&name).filter(|service| {
                    fields
                        .get("type")
                        .and_then(toml::Value::as_str)
                        .is_none_or(|t| t == service.kind().as_ref())
                }) {
                    builder = builder.add_source(config::Config::try_from(existing).map_err(err)?);
                }

                // layer new connection settings on top of any existing ones
                let mut config: service::Config = builder
                    .add_source(config::Config::try_from(&fields).map_err(err)?)
                    .build()
                    .and_then(|c| c.try_deserialize())
                    .map_err(err)?;

                config.set_name(&name);
                config.resolve(self.dir())?;
                self.services.insert(name, config);
            }
        }

        Ok(self)
    }

    /// Resolves a [`service::Config`] of the given `kind` for a given connection.
    ///
    /// Global [`ClientParameters`] act as fallback defaults beneath the connection's
    /// settings. When environment loading is enabled, `BUGBITE_<CONNECTION>_*` overrides
    /// (or `BUGBITE_CONNECTION_*` for ad-hoc URLs) are layered on top.
    pub(crate) fn get_service_config(
        &self,
        kind: ServiceKind,
        connection: &str,
    ) -> crate::Result<service::Config> {
        let (base, env_prefix) = if let Some(config) = self.services.get(connection) {
            if config.kind() != kind {
                return Err(Error::InvalidValue(format!(
                    "invalid service type: {}",
                    config.kind()
                )));
            }

            let env_prefix = format!(
                "BUGBITE_{}",
                connection.replace('-', "_").to_ascii_uppercase()
            );
            (Cow::Borrowed(config), env_prefix)
        } else if let Ok(config) = service::Config::new(kind, connection) {
            (Cow::Owned(config), "BUGBITE_CONNECTION".to_string())
        } else {
            return Err(Error::InvalidValue(format!(
                "unknown connection: {connection}"
            )));
        };

        let mut builder = config::Config::builder()
            .add_source(config::Config::try_from(&self.client).unwrap())
            .add_source(config::Config::try_from(&base).unwrap());

        if self.use_env {
            builder = builder.add_source(Self::env_source(&env_prefix));
        }

        let mut config: service::Config = builder
            .build()
            .and_then(|c| c.try_deserialize())
            .map_err(|e| {
                Error::Config(format!("failed loading service config: {connection}: {e}"))
            })?;

        // resolve relative paths
        config.resolve(self.dir())?;

        Ok(config)
    }

    /// Get the service variant for the selected connection if it exists.
    pub fn service(&self) -> Option<ServiceKind> {
        self.connection
            .as_ref()
            .and_then(|connection| self.services.get(connection))
            .map(|config| config.kind())
            .or(self.service)
    }

    /// Return the mapping of registered service connections.
    pub fn services(&self) -> &BTreeMap<String, service::Config> {
        &self.services
    }

    /// Return the configuration directory if set.
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Build a service of type `T` from `connection`.
    pub fn build_service<T: FromConfig>(&self, connection: &str) -> crate::Result<T> {
        T::from_config(self, connection)
    }

    /// Return a service builder of type `T::Builder` for `connection`.
    pub fn service_builder<T: FromConfig>(&self, connection: &str) -> crate::Result<T::Builder> {
        T::config_builder(self, connection)
    }
}

/// Construct a service or its builder from a named connection in [`Config`].
pub trait FromConfig: Sized {
    type Builder: ServiceBuild<Service = Self>;

    /// Return a builder initialized from `connection` in `config`.
    fn config_builder(config: &Config, connection: &str) -> crate::Result<Self::Builder>;

    /// Build the service directly from `connection` in `config`.
    fn from_config(config: &Config, connection: &str) -> crate::Result<Self> {
        Self::config_builder(config, connection)?.build()
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use tempfile::tempdir;

    use crate::service::bugzilla::Bugzilla;
    use crate::service::redmine::Redmine;

    use super::*;

    #[test]
    fn bundled_connection_names_are_valid() {
        let config = Config::builder().bundled(true).build().unwrap();
        for name in config.services.keys() {
            service::validate_connection_name(name).unwrap();
        }
    }

    #[test]
    fn load() {
        let mut config = Config::builder().bundled(true).build().unwrap();
        assert!(!config.services.is_empty());
        let len = config.services.len();

        // verify bundled gentoo connection doesn't set a user
        let service = Bugzilla::config_builder(&config, "gentoo")
            .unwrap()
            .build()
            .unwrap();
        assert!(service.config().auth.user.is_none());

        let dir = tempdir().unwrap();
        env::set_current_dir(dir.path()).unwrap();

        // create service files
        let service1 = indoc::indoc! {r#"
            [new1]
            type = "bugzilla"
            base = "https://random.bugzilla.site/"
        "#};
        fs::write("1.toml", service1).unwrap();
        let service2 = indoc::indoc! {r#"
            [new2]
            type = "redmine"
            base = "https://random.redmine.site/"
        "#};
        fs::write("2.toml", service2).unwrap();
        let gentoo = indoc::indoc! {r#"
            [gentoo]
            type = "bugzilla"
            base = "https://bugs.gentoo.org/"
            user = "user@email.com"
        "#};
        fs::write("gentoo.toml", gentoo).unwrap();
        let gcc = indoc::indoc! {r#"
            [gcc]
            user = "user@email.com"
        "#};
        fs::write("gcc.toml", gcc).unwrap();

        // add new service from file
        config.load("1.toml").unwrap();
        assert!(config.services.len() == len + 1);

        // add new services from dir
        config.load(dir.path()).unwrap();
        assert!(config.services.len() == len + 2);

        // verify gentoo connection was overridden
        let service = Bugzilla::config_builder(&config, "gentoo")
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(
            service.config().auth.user.as_deref().unwrap(),
            "user@email.com"
        );

        // verify gcc connection overrides only the given fields
        let service = Bugzilla::config_builder(&config, "gcc")
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(
            service.config().auth.user.as_deref().unwrap(),
            "user@email.com"
        );
        assert_eq!(service.base_url().as_str(), "https://gcc.gnu.org/bugzilla/");
    }

    #[test]
    fn load_layering() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("services.toml");

        let mut config = Config::new();

        // Initial connection with non-default settings
        fs::write(
            &path,
            indoc::indoc! {r#"
                [tracker]
                type = "bugzilla"
                base = "https://example.com"
            "#},
        )
        .unwrap();
        config.load(&path).unwrap();

        // Same type (omitted): keeps `type`, `base`, and updates only what's specified
        fs::write(
            &path,
            indoc::indoc! {r#"
                [tracker]
                user = "user@email.com"
            "#},
        )
        .unwrap();
        config.load(&path).unwrap();

        let bz = Bugzilla::config_builder(&config, "tracker")
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(bz.name(), Some("tracker"));
        assert_eq!(bz.base_url().as_str(), "https://example.com/");
        assert_eq!(bz.config().auth.user.as_deref().unwrap(), "user@email.com");

        // Different type: replaces entry instead of inheriting old backend fields
        fs::write(
            &path,
            indoc::indoc! {r#"
                [tracker]
                type = "redmine"
                base = "https://example.com"
            "#},
        )
        .unwrap();
        config.load(&path).unwrap();

        assert!(Bugzilla::config_builder(&config, "tracker").is_err());

        let rm = Redmine::config_builder(&config, "tracker")
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(rm.name(), Some("tracker"));
        assert_eq!(rm.kind(), ServiceKind::Redmine);
        assert_eq!(rm.base_url().as_str(), "https://example.com/");
    }

    #[test]
    fn load_legacy_flat_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("legacy.toml");

        // flat layout
        fs::write(
            &path,
            indoc::indoc! {r#"
                name = "gcc"
                type = "bugzilla"
                base = "https://example.com"
            "#},
        )
        .unwrap();

        let mut config = Config::new();
        let err = config.load(&path).unwrap_err();

        assert!(matches!(err, Error::Config(_)));
        assert!(err.to_string().contains("legacy flat service config"));

        // table layout
        fs::write(
            &path,
            indoc::indoc! {r#"
                [gcc]
                type = "bugzilla"
                base = "https://example.com"
            "#},
        )
        .unwrap();
        assert!(config.load(&path).is_ok());
    }
}
