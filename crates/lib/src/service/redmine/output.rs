use std::fmt::{self, Write};

use itertools::Itertools;

use crate::output::{Render, columns, output_custom_fields, output_field, output_field_wrapped};
use crate::service::redmine::Redmine;
use crate::service::redmine::objects::*;

impl Render<Comment> for Redmine {
    fn render<W: Write + ?Sized>(&self, item: &Comment, f: &mut W, width: usize) -> fmt::Result {
        item.render(f, width)
    }
}

impl Comment {
    pub(crate) fn render<W: Write + ?Sized>(&self, f: &mut W, width: usize) -> fmt::Result {
        if self.count != 0 {
            write!(f, "Comment #{} ", self.count)?;
        } else {
            write!(f, "Description ")?;
        }
        writeln!(f, "by {}, {}", self.user, self.created)?;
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

impl Render<Issue> for Redmine {
    fn render<W>(&self, item: &Issue, f: &mut W, width: usize) -> fmt::Result
    where
        W: Write + ?Sized,
    {
        item.render(f, width)
    }
}

impl Issue {
    pub(crate) fn render<W: Write + ?Sized>(&self, f: &mut W, width: usize) -> fmt::Result {
        output_field_wrapped!(f, "Subject", &self.subject, width);
        output_field!(f, "Assignee", &self.assigned_to, width);
        output_field!(f, "Reporter", &self.author, width);
        output_field!(f, "Status", &self.status, width);
        output_field!(f, "Tracker", &self.tracker, width);
        output_field!(f, "Priority", &self.priority, width);
        output_field!(f, "Created", &self.created, width);
        output_field!(f, "Updated", &self.updated, width);
        output_field!(f, "Closed", &self.closed, width);
        writeln!(f, "{:<12} : {}", "ID", self.id)?;

        // TODO: add cached custom field name support
        output_custom_fields(f, &self.custom_fields, width)?;

        if !self.comments.is_empty() {
            writeln!(f, "{:<12} : {}", "Comments", self.comments.len())?;
        }

        // render comments
        for comment in &self.comments {
            writeln!(f)?;
            comment.render(f, width)?;
        }

        Ok(())
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.render(f, columns())
    }
}
