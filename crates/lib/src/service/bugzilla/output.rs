use std::fmt::{self, Write};

use crate::output::*;
use crate::service::bugzilla::Bugzilla;
use crate::service::bugzilla::objects::*;

impl Render<Attachment> for Bugzilla {
    fn render<W>(&self, item: &Attachment, f: &mut W, width: usize) -> fmt::Result
    where
        W: Write + ?Sized,
    {
        item.render(f, width)
    }
}

impl Render<Comment> for Bugzilla {
    fn render<W>(&self, item: &Comment, f: &mut W, width: usize) -> fmt::Result
    where
        W: fmt::Write + ?Sized,
    {
        item.render(f, width)
    }
}

impl Render<Event> for Bugzilla {
    fn render<W>(&self, item: &Event, f: &mut W, width: usize) -> fmt::Result
    where
        W: fmt::Write + ?Sized,
    {
        item.render(f, width)
    }
}

impl Render<Change> for Bugzilla {
    fn render<W>(&self, item: &Change, f: &mut W, width: usize) -> fmt::Result
    where
        W: fmt::Write + ?Sized,
    {
        item.render(f, width)
    }
}

impl Render<BugUpdate<'_>> for Bugzilla {
    fn render<W>(&self, item: &BugUpdate<'_>, f: &mut W, width: usize) -> fmt::Result
    where
        W: Write + ?Sized,
    {
        item.render(f, width)
    }
}

impl Render<Bug> for Bugzilla {
    fn render<W>(&self, item: &Bug, f: &mut W, width: usize) -> fmt::Result
    where
        W: Write + ?Sized,
    {
        // render custom fields using cached names if available
        let fields = self.cache().fields_sync();
        item.fmt(f, width, fields.as_deref())
    }
}
