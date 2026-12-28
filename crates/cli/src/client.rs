use std::path::PathBuf;

use bugbite::service::{ClientParameters, Proxy};
use clap::Args;

#[derive(Args, Debug)]
#[clap(next_help_heading = "Client options")]
pub(crate) struct ClientOptions {
    /// concurrent requests limit
    #[arg(short = 'C', long, value_name = "VALUE")]
    concurrent: Option<usize>,

    /// custom root certificate
    #[arg(long, value_name = "PATH", conflicts_with = "insecure")]
    certificate: Option<PathBuf>,

    /// ignore invalid certificates
    #[arg(
        short = 'I',
        long,
        num_args = 0,
        default_missing_value = "true",
        conflicts_with = "certificate"
    )]
    insecure: Option<bool>,

    /// proxy configuration (defaults to "system")
    ///
    /// Accepts "system" (inherit environment/OS settings), "none" (disable proxies), or a proxy URL.
    #[arg(short = 'P', long, value_name = "PROXY")]
    proxy: Option<Proxy>,

    /// request timeout in seconds
    #[arg(short, long, value_name = "SECONDS")]
    timeout: Option<f64>,
}

impl From<ClientOptions> for ClientParameters {
    fn from(value: ClientOptions) -> Self {
        Self {
            certificate: value.certificate,
            concurrent: value.concurrent,
            insecure: value.insecure,
            proxy: value.proxy,
            timeout: value.timeout,
        }
    }
}
