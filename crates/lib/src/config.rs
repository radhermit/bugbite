use std::collections::BTreeMap;
use std::fs;

use camino::{Utf8Path, Utf8PathBuf};
use include_dir::{Dir, include_dir};
use serde::{Deserialize, Serialize};
use url::Url;
use walkdir::WalkDir;

use crate::Error;
use crate::service::{self, ClientParameters, ServiceKind};
use crate::traits::Merge;
use crate::utils::config_dir;

/// Bundled service data.
static BUNDLED_SERVICES: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/services");

/// Builder for a [`Config`].
#[derive(Debug, Default)]
pub struct ConfigBuilder {
    dir: Option<Utf8PathBuf>,
    bundled: bool,
    env: bool,
    paths: Vec<Utf8PathBuf>,
}

impl ConfigBuilder {
    /// Load `bugbite.toml` and `services/` from `dir`.
    pub fn dir<P: AsRef<Utf8Path>>(mut self, dir: P) -> Self {
        self.dir = Some(dir.as_ref().to_owned());
        self
    }

    /// Include bundled `services/*` definitions.
    pub fn bundled(mut self, enabled: bool) -> Self {
        self.bundled = enabled;
        self
    }

    /// Apply `BUGBITE_*` environment overrides.
    pub fn env(mut self, enabled: bool) -> Self {
        self.env = enabled;
        self
    }

    /// Layer an additional service file or directory after `dir/services`.
    pub fn load<P: AsRef<Utf8Path>>(mut self, path: P) -> Self {
        self.paths.push(path.as_ref().to_owned());
        self
    }

    /// Build the [`Config`].
    pub fn build(self) -> crate::Result<Config> {
        let mut builder = config::Config::builder();

        if let Some(dir) = &self.dir {
            let path = dir.join("bugbite.toml");
            builder = builder.add_source(config::File::from(path.as_std_path()).required(false));
        }

        if self.env {
            builder = builder.add_source(Config::env_source("BUGBITE"));
        }

        let mut config: Config = builder
            .build()
            .and_then(|c| c.try_deserialize())
            .map_err(|e| Error::Config(format!("failed loading bugbite config: {e}")))?;

        config.use_env = self.env;

        if self.bundled {
            config.load_bundled()?;
        }

        if let Some(dir) = &self.dir {
            let services_dir = dir.join("services");
            if services_dir.exists() {
                config.load(&services_dir)?;
            }
        }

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
    pub services: BTreeMap<String, service::Config>,

    /// Flag to control loading settings from the environment.
    #[serde(skip)]
    use_env: bool,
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

    /// Layer bundled `services/*` definitions into `self`.
    pub fn load_bundled(&mut self) -> crate::Result<&mut Self> {
        let mut bundled: Vec<_> = BUNDLED_SERVICES
            .files()
            .filter(|f| f.path().extension().and_then(|s| s.to_str()) == Some("toml"))
            .collect();
        bundled.sort_by_key(|f| f.path());

        let services: BTreeMap<String, service::Config> = bundled
            .into_iter()
            .fold(config::Config::builder(), |b, f| {
                let src = f
                    .contents_utf8()
                    .expect("bundled service TOML must be UTF-8");
                b.add_source(config::File::from_str(src, config::FileFormat::Toml))
            })
            .build()
            .and_then(|c| c.try_deserialize())
            .map_err(|e| Error::Config(format!("failed loading services: {e}")))?;

        self.services.extend(services);
        Ok(self)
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
    /// If a connection with the same name is already registered with the same service type,
    /// the file's settings are layered on top of it so only the differing fields need to be
    /// specified. Changing service `type` replaces the existing entry instead.
    pub fn load<P: AsRef<Utf8Path>>(&mut self, path: P) -> crate::Result<&mut Self> {
        let path = path.as_ref();
        let files = if path.is_dir() {
            let mut files = Vec::new();
            for entry in WalkDir::new(path).follow_links(true).sort_by_file_name() {
                let entry = entry.map_err(|e| Error::Config(format!("{path}: {e}")))?;
                let file = entry.path();
                if file.is_file() && file.extension().and_then(|s| s.to_str()) == Some("toml") {
                    let file = Utf8Path::from_path(file).ok_or_else(|| {
                        Error::Config(format!("non-UTF-8 path: {}", file.display()))
                    })?;
                    files.push(file.to_owned());
                }
            }
            files
        } else {
            vec![path.to_owned()]
        };

        for file in files {
            let tables: BTreeMap<String, toml::Table> = config::Config::builder()
                .add_source(config::File::from(file.as_std_path()).required(true))
                .build()
                .and_then(|c| c.try_deserialize())
                .map_err(|e| {
                    // TODO: drop this error handling at some point
                    let legacy = fs::read_to_string(&file)
                        .ok()
                        .and_then(|s| toml::from_str::<toml::Table>(&s).ok())
                        .is_some_and(|t| t.values().any(|v| !v.is_table()));

                    if legacy {
                        Error::Config(format!(
                            "{file}: legacy flat service config; wrap entries in a [<connection>] table"
                        ))
                    } else {
                        Error::Config(format!("{file}: {e}"))
                    }
                })?;

            for (name, overlay) in tables {
                service::validate_connection_name(&name)?;
                let err = |e| Error::Config(format!("{file} [{name}]: {e}"));

                let existing = self.services.get(&name);
                let switching_type = existing.is_some_and(|e| {
                    overlay
                        .get("type")
                        .and_then(|v| v.as_str())
                        .is_some_and(|t| t != e.kind().as_ref())
                });

                let mut builder = config::Config::builder();
                if let Some(existing) = existing.filter(|_| !switching_type) {
                    builder = builder.add_source(config::Config::try_from(existing).map_err(err)?);
                }

                let config: service::Config = builder
                    .add_source(config::Config::try_from(&overlay).map_err(err)?)
                    .build()
                    .and_then(|c| c.try_deserialize())
                    .map_err(err)?;

                self.services.insert(name, config);
            }
        }

        Ok(self)
    }

    /// Resolve a [`service::Config`] for `kind` from `connection` or the configured default.
    ///
    /// Named connections layer `BUGBITE_<CONNECTION>_*` environment overrides on top of the
    /// registered entry; ad-hoc URLs skip environment overrides. Global [`ClientParameters`]
    /// are merged last without overwriting connection-specific values.
    pub(crate) fn get_kind(
        &self,
        kind: ServiceKind,
        connection: Option<&str>,
    ) -> crate::Result<service::Config> {
        let connection = connection
            .or(self.connection.as_deref())
            .ok_or_else(|| Error::InvalidValue("no connection specified".to_string()))?;

        // get default config
        let (default_config, env_prefix) =
            if let Some(config) = self.services.get(connection).cloned() {
                if config.kind() != kind {
                    return Err(Error::InvalidValue(format!(
                        "invalid service type: {}",
                        config.kind()
                    )));
                }
                (config, service::connection_env_prefix(connection))
            } else if Url::parse(connection).is_ok() {
                let config = service::Config::new(kind, connection)?;
                (config, "BUGBITE_CONNECTION".to_string())
            } else {
                return Err(Error::InvalidValue(format!(
                    "unknown connection: {connection}"
                )));
            };

        // load default settings
        let default_source = config::Config::try_from(&default_config).map_err(|e| {
            Error::Config(format!(
                "failed loading default service config: {connection}: {e}"
            ))
        })?;
        let mut builder = config::Config::builder().add_source(default_source);

        // load custom user service options from connection specific env vars
        if self.use_env {
            builder = builder.add_source(Self::env_source(&env_prefix));
        }

        let mut config: service::Config = builder
            .build()
            .and_then(|c| c.try_deserialize())
            .map_err(|e| {
                Error::Config(format!("failed loading service config: {connection}: {e}"))
            })?;

        // merge default client parameters
        config.merge(self.client.clone());

        Ok(config)
    }

    /// Get the service variant for the selected connection if it exists.
    pub fn service(&self) -> Option<ServiceKind> {
        self.service.or_else(|| {
            self.connection
                .as_ref()
                .and_then(|connection| self.services.get(connection))
                .map(|config| config.kind())
        })
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use camino_tempfile::tempdir;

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
        let service = Bugzilla::config_builder(&config, Some("gentoo"))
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
        let service = Bugzilla::config_builder(&config, Some("gentoo"))
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(
            service.config().auth.user.as_deref().unwrap(),
            "user@email.com"
        );

        // verify gcc connection overrides only the given fields
        let service = Bugzilla::config_builder(&config, Some("gcc"))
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

        let bz = Bugzilla::config_builder(&config, Some("tracker"))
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

        assert!(Bugzilla::config_builder(&config, Some("tracker")).is_err());

        let rm = Redmine::config_builder(&config, Some("tracker"))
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
