use std::fmt::{self, Write};

use indexmap::IndexSet;
use itertools::Itertools;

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

impl Attachment {
    pub(crate) fn render<W: fmt::Write + ?Sized>(&self, f: &mut W, width: usize) -> fmt::Result {
        let obsolete = if self.is_obsolete { " (obsolete)" } else { "" };
        let deleted = if self.is_deleted() { " (deleted)" } else { "" };
        let line = if self.summary != self.file_name {
            format!(
                "{}: {} ({}){obsolete}{deleted}",
                self.id, self.summary, self.file_name
            )
        } else {
            format!("{}: {}{deleted}", self.id, self.summary)
        };

        writeln!(f, "{}", truncate(&line, width))?;

        let line = format!(
            "  ({}) {:#}, created by {}, {}",
            if self.is_patch {
                "patch"
            } else {
                &self.content_type
            },
            self.size,
            self.creator,
            self.updated
        );
        verbose!(f, "{line}")?;

        Ok(())
    }
}

impl fmt::Display for Attachment {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.render(f, columns())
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

impl Comment {
    pub(crate) fn render<W: fmt::Write + ?Sized>(&self, f: &mut W, width: usize) -> fmt::Result {
        if self.count != 0 {
            write!(f, "Comment #{}", self.count)?;
        } else {
            write!(f, "Description")?;
        }
        if !self.tags.is_empty() {
            write!(f, " ({})", self.tags.iter().join(", "))?;
        }
        if self.is_private {
            write!(f, " (private)")?;
        }
        writeln!(f, " by {}, {}", self.creator, self.created)?;
        writeln!(f, "{}", "-".repeat(width))?;
        let wrapped = textwrap::wrap(self.text.trim(), width);
        writeln!(f, "{}", wrapped.iter().join("\n"))
    }
}

impl fmt::Display for Comment {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.render(f, columns())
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

impl Event {
    pub(crate) fn render<W: fmt::Write + ?Sized>(&self, f: &mut W, width: usize) -> fmt::Result {
        if !self.changes.is_empty() {
            writeln!(f, "Changes made by {}, {}", self.who, self.when)?;
            writeln!(f, "{}", "-".repeat(width))?;
            for change in &self.changes {
                change.render(f, width)?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.render(f, columns())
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

impl Change {
    pub(crate) fn render<W: fmt::Write + ?Sized>(&self, f: &mut W, _width: usize) -> fmt::Result {
        let name = &self.field_name;
        match (self.removed.as_deref(), self.added.as_deref()) {
            (Some(removed), None) => writeln!(f, "{name}: -{removed}"),
            (Some(removed), Some(added)) => writeln!(f, "{name}: {removed} -> {added}"),
            (None, Some(added)) => writeln!(f, "{name}: +{added}"),
            (None, None) => panic!("invalid change"),
        }
    }
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.render(f, columns())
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

impl BugUpdate<'_> {
    pub(crate) fn render<W: fmt::Write + ?Sized>(&self, f: &mut W, width: usize) -> fmt::Result {
        match self {
            Self::Comment(comment) => comment.render(f, width),
            Self::Event(event) => event.render(f, width),
        }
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

impl Bug {
    pub(crate) fn fmt<W: fmt::Write + ?Sized>(
        &self,
        f: &mut W,
        width: usize,
        fields: Option<&IndexSet<BugzillaField>>,
    ) -> fmt::Result {
        output_field_wrapped!(f, "Summary", &self.summary, width);
        output_field!(f, "Assignee", &self.assigned_to, width);
        output_field!(f, "QA", &self.qa_contact, width);
        output_field!(f, "Creator", &self.creator, width);
        output_field!(f, "Created", &self.created, width);
        output_field!(f, "Updated", &self.updated, width);
        output_field!(f, "Deadline", &self.deadline, width);
        output_field!(f, "Status", &self.status, width);
        output_field!(f, "Resolution", &self.resolution, width);
        output_field!(f, "Duplicate of", &self.duplicate_of, width);
        output_field!(f, "Whiteboard", &self.whiteboard, width);
        output_field!(f, "Component", &self.component, width);
        output_field!(f, "Version", &self.version, width);
        output_field!(f, "Target", &self.target, width);
        output_field!(f, "Product", &self.product, width);
        output_field!(f, "Platform", &self.platform, width);
        output_field!(f, "OS", &self.op_sys, width);
        output_field!(f, "Priority", &self.priority, width);
        output_field!(f, "Severity", &self.severity, width);
        writeln!(f, "{:<12} : {}", "ID", self.id)?;
        wrapped_csv(f, "Alias", &self.alias, width)?;
        wrapped_csv(f, "Groups", &self.groups, width)?;
        wrapped_csv(f, "Keywords", &self.keywords, width)?;
        wrapped_csv(f, "CC", &self.cc, width)?;
        wrapped_csv(f, "Flags", &self.flags, width)?;
        wrapped_csv(f, "Tags", &self.tags, width)?;
        wrapped_csv(f, "Blocks", &self.blocks, width)?;
        wrapped_csv(f, "Depends on", &self.depends_on, width)?;
        output_field!(f, "URL", &self.url, width);
        if !self.see_also.is_empty() {
            truncated_list(f, "See also", &self.see_also, width)?;
        }

        // render custom fields using cached names if available
        let custom_fields = self.custom_fields.iter().map(|(k, v)| {
            let name = fields
                .and_then(|f| f.get(k.as_str()))
                .map(|f| f.name.as_ref())
                .unwrap_or(k.as_str());
            (name, v)
        });
        output_custom_fields(f, custom_fields, width)?;

        if !self.comments.is_empty() {
            writeln!(f, "{:<12} : {}", "Comments", self.comments.len())?;
        }

        if !self.history.is_empty() {
            writeln!(f, "{:<12} : {}", "Changes", self.history.len())?;
        }

        if !self.attachments.is_empty() {
            writeln!(f, "\n{:<12} : {}", "Attachments", self.attachments.len())?;
            writeln!(f, "{}", "-".repeat(width))?;
            for attachment in &self.attachments {
                attachment.render(f, width)?;
            }
        }

        // render updates in order of occurrence
        for update in self.updates() {
            writeln!(f)?;
            update.render(f, width)?;
        }

        Ok(())
    }
}

impl fmt::Display for Bug {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.fmt(f, columns(), None)
    }
}
