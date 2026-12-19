use std::fs;
use std::io::{Write, stdout};
use std::path::{Path, PathBuf, is_separator};

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::traits::Merge;
use crate::utils::config_dir;

/// Source location for a request template, either by config name or filesystem path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Template {
    /// Named template stored under the service's config template directory.
    Name(String),
    /// Direct filesystem path (or `-` for stdout when saving).
    Path(PathBuf),
}

impl From<&str> for Template {
    fn from(value: &str) -> Self {
        if value == "-" || value.contains(is_separator) {
            Self::Path(PathBuf::from(value))
        } else {
            Self::Name(value.to_string())
        }
    }
}

impl From<String> for Template {
    fn from(value: String) -> Self {
        Self::from(value.as_str())
    }
}

impl From<PathBuf> for Template {
    fn from(value: PathBuf) -> Self {
        Self::Path(value)
    }
}

impl From<&Path> for Template {
    fn from(value: &Path) -> Self {
        Self::Path(value.to_path_buf())
    }
}

/// Serialize a request template to TOML, returning an error if the output is empty.
fn render_template<T: Serialize + ?Sized>(template: &T, label: &str) -> crate::Result<String> {
    let data = toml::to_string(template)
        .map_err(|e| Error::InvalidValue(format!("failed serializing template: {e}")))?;
    if data.trim().is_empty() {
        return Err(Error::InvalidValue(format!(
            "empty request template: {label}"
        )));
    }
    Ok(data)
}

pub trait RequestTemplate: Serialize {
    type Params: for<'a> Deserialize<'a> + Merge;
    const TYPE: &'static str;

    /// Name of the service connection if it exists.
    fn connection_name(&self) -> Option<&str>;

    /// Parameters for the related request.
    fn params(&mut self) -> &mut Self::Params;

    /// Return the config path for a named template.
    fn config_path(&self, name: &str) -> crate::Result<PathBuf> {
        if name.trim().is_empty() || name == "-" || name.contains(is_separator) {
            return Err(Error::InvalidValue(format!(
                "invalid template name: {name:?}"
            )));
        }

        match (self.connection_name(), config_dir()?) {
            (Some(conn), Some(dir)) => {
                Ok(dir.join(format!("templates/{conn}/{}/{name}", Self::TYPE)))
            }
            _ => Ok(PathBuf::from(name)),
        }
    }

    /// Load a request template from a named template in the config directory.
    fn load_template_from_name(&mut self, name: &str) -> crate::Result<&mut Self> {
        let path = self.config_path(name)?;
        self.load_template_from_path(path)
    }

    /// Load a request template from a given file path.
    fn load_template_from_path<P: AsRef<Path>>(&mut self, path: P) -> crate::Result<&mut Self> {
        let path = path.as_ref();
        let data = fs::read_to_string(path).map_err(|e| {
            Error::InvalidValue(format!("failed loading template: {}: {e}", path.display()))
        })?;
        let params = toml::from_str(&data).map_err(|e| {
            Error::InvalidValue(format!("failed parsing template: {}: {e}", path.display()))
        })?;
        self.params().merge(params);

        Ok(self)
    }

    /// Load multiple request templates from names or paths in order.
    fn load_templates<I, T>(&mut self, templates: I) -> crate::Result<&mut Self>
    where
        I: IntoIterator<Item = T>,
        T: Into<Template>,
    {
        for template in templates {
            match template.into() {
                Template::Name(name) => self.load_template_from_name(&name)?,
                Template::Path(path) => self.load_template_from_path(path)?,
            };
        }
        Ok(self)
    }

    /// Save a request template to a named template in the config directory.
    fn save_template_to_name(&self, name: &str) -> crate::Result<()> {
        let path = self.config_path(name)?;
        self.save_template_to_path(path)
    }

    /// Save a request template to a given file path (or `-` for stdout).
    fn save_template_to_path<P: AsRef<Path>>(&self, path: P) -> crate::Result<()> {
        let path = path.as_ref();
        if path == Path::new("-") {
            let data = render_template(self, "-")?;
            write!(stdout(), "{data}")?;
            return Ok(());
        }

        let data = render_template(self, &path.display().to_string())?;
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| Error::IO(format!("failed creating template dir: {e}")))?;
        }
        fs::write(path, data)
            .map_err(|e| Error::IO(format!("failed saving template: {}: {e}", path.display())))?;

        Ok(())
    }

    /// Save a request template to a name, path, or stdout (`-`).
    fn save_template<T: Into<Template>>(&self, template: T) -> crate::Result<()> {
        match template.into() {
            Template::Name(name) => self.save_template_to_name(&name),
            Template::Path(path) => self.save_template_to_path(path),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::env;

    use tempfile::tempdir;

    use crate::service::bugzilla::Bugzilla;
    use crate::test::*;

    use super::*;

    #[tokio::test]
    async fn request_template() {
        let server = TestServer::new().await;
        let service = Bugzilla::new(server.uri()).unwrap();
        let mut request1 = service.search();
        let mut request2 = service.search();

        // invalid names
        for name in [" ", "", "\t", "-", "dir/template"] {
            let err = request1.save_template_to_name(name).unwrap_err();
            assert_err_re!(err, "invalid template name: ");
            let err = request2.load_template_from_name(name).unwrap_err();
            assert_err_re!(err, "invalid template name: ");
        }

        // empty template
        let err = request1.save_template_to_name("test").unwrap_err();
        assert_err_re!(err, "empty request template: test");
        let err = request1.save_template_to_path("-").unwrap_err();
        assert_err_re!(err, "empty request template: -");

        // create temporary config dir
        let dir = tempdir().unwrap();
        env::set_current_dir(dir.path()).unwrap();
        let path = dir.path().join("dir/template");

        let time = "1d".parse().unwrap();
        request1 = request1.created(time);

        // save to specific path
        request1.save_template_to_path(&path).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap().trim(),
            r#"created = "1d""#
        );
        assert_ne!(request1, request2);
        request2.load_template_from_path(&path).unwrap();
        assert_eq!(request1, request2);

        // unnamed services save to current working directory
        request1.save_template_to_name("test").unwrap();
        assert_eq!(
            fs::read_to_string("test").unwrap().trim(),
            r#"created = "1d""#
        );
        request2.load_template_from_name("test").unwrap();
        assert_eq!(request1, request2);

        // named services save to config dir path
        let service = Bugzilla::builder(server.uri())
            .unwrap()
            .name("service")
            .build()
            .unwrap();
        let time = "2d".parse().unwrap();
        let request1 = service.search().created(time);
        let mut request2 = service.search();

        // depends on linux specific config dir handling
        if cfg!(target_os = "linux") {
            // $XDG_CONFIG_HOME takes precedence over $HOME
            unsafe {
                env::set_var("HOME", dir.path());
                env::set_var("XDG_CONFIG_HOME", dir.path());
            }
            request1.save_template_to_name("test").unwrap();
            assert_eq!(
                fs::read_to_string("bugbite/templates/service/search/test")
                    .unwrap()
                    .trim(),
                r#"created = "2d""#
            );
            request2.load_template_from_name("test").unwrap();
            assert_eq!(request1, request2);

            // $HOME is used when $XDG_CONFIG_HOME is unset
            unsafe { env::remove_var("XDG_CONFIG_HOME") };
            request1.save_template_to_name("test").unwrap();
            assert_eq!(
                fs::read_to_string(".config/bugbite/templates/service/search/test")
                    .unwrap()
                    .trim(),
                r#"created = "2d""#
            );
            request2.load_template_from_name("test").unwrap();
            assert_eq!(request1, request2);
        }
    }
}
