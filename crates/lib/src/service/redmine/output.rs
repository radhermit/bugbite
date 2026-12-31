use std::fmt::{self, Write};

use crate::output::Render;
use crate::service::redmine::Redmine;
use crate::service::redmine::objects::*;

impl Render<Comment> for Redmine {
    fn render<W: Write + ?Sized>(&self, item: &Comment, f: &mut W, width: usize) -> fmt::Result {
        item.render(f, width)
    }
}

impl Render<Issue> for Redmine {
    fn render<W>(&self, item: &Issue, f: &mut W, width: usize) -> fmt::Result
    where
        W: Write + ?Sized,
    {
        item.render(f, width)
    }
}
