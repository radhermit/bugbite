use anyhow::anyhow;
use bugbite::config::{Config, FromConfig};
use bugbite::template::RequestTemplate;
use clap::Args;

pub(crate) mod bugzilla;
pub(crate) mod github;
pub(crate) mod redmine;

#[derive(Args, Debug)]
#[clap(next_help_heading = "Service options")]
struct ServiceOptions {
    /// Target connection name
    #[arg(short, long)]
    connection: Option<String>,
}

impl ServiceOptions {
    /// Resolve the connection name and return a configured service builder.
    fn builder<T: FromConfig>(&self, config: &Config) -> anyhow::Result<T::Builder> {
        let connection = self
            .connection
            .as_deref()
            .or(config.connection.as_deref())
            .ok_or_else(|| anyhow!("no connection specified"))?;

        Ok(config.service_builder::<T>(connection)?)
    }
}

#[derive(Args, Debug)]
#[clap(next_help_heading = "Template options")]
pub(super) struct TemplateOptions {
    /// skip service interaction
    #[arg(short = 'n', long)]
    dry_run: bool,

    /// read attributes from templates
    #[arg(long, value_name = "NAME[,...]", value_delimiter = ',')]
    from: Option<Vec<String>>,

    /// write attributes to template
    #[arg(long, value_name = "NAME")]
    to: Option<String>,
}

impl TemplateOptions {
    /// Load templates specified by CLI options into a request.
    pub(crate) fn load<T: RequestTemplate>(&self, request: &mut T) -> bugbite::Result<()> {
        if let Some(values) = &self.from {
            request.load_templates(values.iter().map(String::as_str))?;
        }
        Ok(())
    }

    /// Save request parameters to a template specified by CLI options.
    pub(crate) fn save<T: RequestTemplate>(&self, request: &T) -> bugbite::Result<()> {
        if let Some(value) = &self.to {
            request.save_template(value.as_str())?;
        }
        Ok(())
    }
}
