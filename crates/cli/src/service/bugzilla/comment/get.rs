use std::io::{IsTerminal, Write};
use std::process::ExitCode;

use anyhow::anyhow;
use bugbite::args::MaybeStdinVec;
use bugbite::output::{RenderExt, columns};
use bugbite::service::bugzilla::Bugzilla;
use bugbite::traits::RequestSend;
use clap::Args;
use itertools::Itertools;

#[derive(Args, Debug)]
#[clap(next_help_heading = "Comment options")]
struct Options {
    /// request comments from bug IDs or aliases
    #[arg(short, long)]
    item_ids: bool,
}

#[derive(Args, Debug)]
pub(super) struct Command {
    #[clap(flatten)]
    options: Options,

    // TODO: rework stdin support once clap supports custom containers
    // See: https://github.com/clap-rs/clap/issues/3114
    /// bug IDs or aliases
    #[clap(required = true, help_heading = "Arguments")]
    ids: Vec<MaybeStdinVec<String>>,
}

impl Command {
    pub(super) async fn run<W>(self, service: &Bugzilla, f: &mut W) -> anyhow::Result<ExitCode>
    where
        W: IsTerminal + Write,
    {
        let ids = self.ids.iter().flatten().collect::<Vec<_>>();
        // text wrap width
        let width = columns().min(90);

        if self.options.item_ids {
            let comments = service.comment().get_item(&ids).send().await?;
            let mut data = ids.iter().zip(comments).peekable();

            while let Some((id, comments)) = data.next() {
                if !comments.is_empty() {
                    // output bug ID header
                    let bug_id = format!("Bug: {id} ");
                    writeln!(f, "{bug_id:=<width$}")?;

                    let mut comments_iter = comments.iter().peekable();
                    while let Some(comment) = comments_iter.next() {
                        // render comment
                        service.write_item(comment, f, width)?;
                        // add new line between comments
                        if comments_iter.peek().is_some() {
                            writeln!(f)?;
                        }
                    }

                    // add new line between bugs
                    if data.peek().is_some() {
                        writeln!(f)?;
                    }
                }
            }
        } else {
            // convert IDs to numeric values
            let ids: Vec<_> = ids
                .into_iter()
                .map(|x| x.parse().map_err(|_| anyhow!("invalid ID: {x}")))
                .try_collect()?;

            let comments = service.comment().get(ids).send().await?;

            let mut comments_iter = comments.iter().peekable();
            while let Some(comment) = comments_iter.next() {
                // render comment
                service.write_item(comment, f, width)?;
                // add new line between comments
                if comments_iter.peek().is_some() {
                    writeln!(f)?;
                }
            }
        };

        Ok(ExitCode::SUCCESS)
    }
}
