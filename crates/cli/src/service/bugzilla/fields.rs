use std::process::ExitCode;

use bugbite::service::bugzilla::Bugzilla;
use bugbite::traits::RequestSend;
use bugbite::tty::TerminalWrite;
use clap::Args;

#[derive(Args, Debug)]
pub(super) struct Command;

impl Command {
    pub(super) async fn run<W>(&self, service: &Bugzilla, f: &mut W) -> anyhow::Result<ExitCode>
    where
        W: TerminalWrite,
    {
        let fields = service.fields().send().await?;
        for field in &fields {
            writeln!(f, "{field}\n")?;
        }
        Ok(ExitCode::SUCCESS)
    }
}
