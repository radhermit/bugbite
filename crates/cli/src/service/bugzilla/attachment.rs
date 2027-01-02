use std::process::ExitCode;

use bugbite::service::bugzilla::Bugzilla;
use bugbite::tty::TerminalWrite;

mod create;
mod get;
mod search;
mod update;

#[derive(clap::Args, Debug)]
pub(crate) struct Command {
    #[command(subcommand)]
    command: Subcommand,
}

impl Command {
    pub(super) async fn run<W>(self, service: &Bugzilla, f: &mut W) -> anyhow::Result<ExitCode>
    where
        W: TerminalWrite,
    {
        self.command.run(service, f).await
    }
}

#[derive(clap::Subcommand, Debug)]
enum Subcommand {
    /// Create attachments
    #[command(visible_alias = "c")]
    Create(Box<create::Command>),

    /// Get attachments
    #[command(visible_alias = "g")]
    Get(Box<get::Command>),

    /// Search attachments
    #[command(visible_alias = "s")]
    Search(Box<search::Command>),

    /// Update attachments
    #[command(visible_alias = "u")]
    Update(Box<update::Command>),
}

impl Subcommand {
    async fn run<W>(self, service: &Bugzilla, f: &mut W) -> anyhow::Result<ExitCode>
    where
        W: TerminalWrite,
    {
        match self {
            Self::Create(cmd) => cmd.run(service, f).await,
            Self::Get(cmd) => cmd.run(service, f).await,
            Self::Search(cmd) => cmd.run(service, f).await,
            Self::Update(cmd) => cmd.run(service, f).await,
        }
    }
}
