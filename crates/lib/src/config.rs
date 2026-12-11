use std::collections::BTreeMap;
use std::fs;

use camino::Utf8Path;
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
}

impl Config {
    /// Create a new Config.
    pub fn new() -> crate::Result<Self> {
        let mut builder = config::Config::builder();
        let config_dir = config_dir()?;

        // load user config if it exists
        if let Some(dir) = &config_dir {
            let path = dir.join("bugbite.toml");
            builder = builder.add_source(config::File::from(path.as_std_path()).required(false));
        }

        // load settings from environment
        builder = builder.add_source(config::Environment::with_prefix("BUGBITE").try_parsing(true));

        // convert settings into config
        let mut config: Config = builder
            .build()
            .and_then(|c| c.try_deserialize())
            .map_err(|e| Error::Config(format!("failed loading bugbite config: {e}")))?;

        // load bundled services
        let mut bundled: Vec<_> = BUNDLED_SERVICES
            .files()
            .filter(|f| f.path().extension().and_then(|s| s.to_str()) == Some("toml"))
            .collect();
        bundled.sort_by_key(|f| f.path());
        let services = bundled.into_iter().fold(config::Config::builder(), |b, f| {
            let src = f
                .contents_utf8()
                .expect("bundled service TOML must be UTF-8");
            b.add_source(config::File::from_str(src, config::FileFormat::Toml))
        });
        config.services = services
            .build()
            .and_then(|c| c.try_deserialize())
            .map_err(|e| Error::Config(format!("failed loading services: {e}")))?;

        // layer user services on top
        if let Some(dir) = &config_dir {
            let services_dir = dir.join("services");
            if services_dir.exists() {
                for entry in WalkDir::new(&services_dir)
                    .follow_links(true)
                    .sort_by_file_name()
                {
                    let entry = entry.map_err(|e| Error::Config(format!("{services_dir}: {e}")))?;
                    let path = entry.path();
                    if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("toml") {
                        let path = Utf8Path::from_path(path).ok_or_else(|| {
                            Error::Config(format!("non-UTF-8 path: {}", path.display()))
                        })?;
                        config.add_config(path)?;
                    }
                }
            }
        }

        Ok(config)
    }

    /// Add a connection config from a given path.
    ///
    /// If a connection with the same name is already registered with the same service type,
    /// the file's settings are layered on top of it so only the differing fields need to be
    /// specified.
    ///
    /// Changing service `type` replaces the existing entry instead.
    fn add_config(&mut self, path: &Utf8Path) -> crate::Result<()> {
        let tables: BTreeMap<String, toml::Table> = config::Config::builder()
            .add_source(config::File::from(path.as_std_path()).required(true))
            .build()
            .and_then(|c| c.try_deserialize())
            .map_err(|e| {
                // TODO: drop this error handling at some point
                let legacy = fs::read_to_string(path)
                    .ok()
                    .and_then(|s| toml::from_str::<toml::Table>(&s).ok())
                    .is_some_and(|t| t.values().any(|v| !v.is_table()));

                if legacy {
                    Error::Config(format!(
                        "{path}: legacy flat service config; wrap entries in a [<connection>] table"
                    ))
                } else {
                    Error::Config(format!("{path}: {e}"))
                }
            })?;

        for (name, overlay) in tables {
            service::validate_connection_name(&name)?;
            let err = |e| Error::Config(format!("{path} [{name}]: {e}"));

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

        Ok(())
    }

    /// Load connections from a given path, merging each over any existing connection of the
    /// same name.
    pub fn load<P: AsRef<Utf8Path>>(&mut self, path: P) -> crate::Result<()> {
        let path = path.as_ref();
        if path.is_dir() {
            for entry in path.read_dir_utf8()? {
                let entry = entry?;
                self.add_config(entry.path())?;
            }
        } else {
            self.add_config(path)?;
        }

        Ok(())
    }

    pub(crate) fn get_kind(
        &self,
        kind: ServiceKind,
        connection: Option<&str>,
    ) -> crate::Result<service::Config> {
        let connection = connection
            .or(self.connection.as_deref())
            .ok_or_else(|| Error::InvalidValue("no connection specified".to_string()))?;

        // get default config
        let default_config = if let Some(config) = self.services.get(connection).cloned() {
            if config.kind() != kind {
                return Err(Error::InvalidValue(format!(
                    "invalid service type: {}",
                    config.kind()
                )));
            }
            config
        } else if Url::parse(connection).is_ok() {
            service::Config::new(kind, connection)?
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

        // load custom user service options from non-connection specific env vars
        builder = builder.add_source(
            config::Environment::with_prefix("BUGBITE")
                .try_parsing(true)
                .prefix_separator("_")
                .separator("__"),
        );

        // load custom user service options from connection specific env vars
        let env_prefix = format!("BUGBITE_{}", connection.to_uppercase());
        builder = builder.add_source(
            config::Environment::with_prefix(&env_prefix)
                .try_parsing(true)
                .prefix_separator("_")
                .separator("__"),
        );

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
    fn load() {
        // ignore system user config
        unsafe { env::set_var("BUGBITE_CONFIG_DIR", "false") };

        let mut config = Config::new().unwrap();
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
    fn add_config_layering() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("services.toml");

        let mut config = Config::default();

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
        config.add_config(&path).unwrap();

        // Same type (omitted): keeps `type`, `base`, and updates only what's specified
        fs::write(
            &path,
            indoc::indoc! {r#"
                [tracker]
                user = "user@email.com"
            "#},
        )
        .unwrap();
        config.add_config(&path).unwrap();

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
        config.add_config(&path).unwrap();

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
    fn add_config_legacy_flat_file() {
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

        let mut config = Config::default();
        let err = config.add_config(&path).unwrap_err();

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
        assert!(config.add_config(&path).is_ok());
    }
}
