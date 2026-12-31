use std::fmt::{self, Write};

use crate::output::*;
use crate::service::github::Github;
use crate::service::github::objects::*;

impl Render<Issue> for Github {
    fn render<W>(&self, item: &Issue, f: &mut W, width: usize) -> fmt::Result
    where
        W: Write + ?Sized,
    {
        output_field_wrapped!(f, "Title", &item.title, width);
        writeln!(f, "{:<12} : {}", "ID", item.id)?;

        Ok(())
    }
}
