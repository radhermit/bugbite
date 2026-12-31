use std::borrow::Borrow;
use std::fmt::{self, Write};
use std::hash::{Hash, Hasher};
use std::ops::Deref;

use indexmap::{IndexMap, IndexSet};
use itertools::Itertools;
use jiff::Timestamp;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use serde_with::{DefaultOnNull, serde_as, skip_serializing_none};
use strum::Display;

use crate::objects::stringify;
use crate::output::{columns, output_custom_fields, output_field, output_field_wrapped};
use crate::service::redmine::IssueField;
use crate::traits::RenderSearch;

#[skip_serializing_none]
#[derive(Deserialize, Serialize, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Issue {
    pub id: u64,
    pub assigned_to: Option<String>,
    pub subject: Option<String>,
    pub status: Option<String>,
    pub tracker: Option<String>,
    pub priority: Option<String>,
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub custom_fields: IndexMap<String, Value>,
    pub closed: Option<Timestamp>,
    pub created: Option<Timestamp>,
    pub updated: Option<Timestamp>,
    pub comments: Vec<Comment>,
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

#[derive(Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct IssueRaw {
    id: u64,
    assigned_to: Option<Person>,
    subject: Option<String>,
    status: Option<Field>,
    tracker: Option<Field>,
    priority: Option<Field>,
    author: Option<Person>,
    #[serde(default, deserialize_with = "deserialize_custom_fields")]
    custom_fields: IndexMap<String, Value>,
    closed_on: Option<Timestamp>,
    created_on: Option<Timestamp>,
    updated_on: Option<Timestamp>,

    description: Option<String>,
    journals: Vec<CommentRaw>,
}

impl IssueRaw {
    pub(crate) fn collapse(mut self, fields: &IndexSet<DataField>) -> Issue {
        let mut issue = Issue {
            id: self.id,
            assigned_to: self.assigned_to.map(|x| x.name),
            subject: self.subject,
            status: self.status.map(|x| x.name),
            tracker: self.tracker.map(|x| x.name),
            priority: self.priority.map(|x| x.name),
            author: self.author.map(|x| x.name),
            custom_fields: self.custom_fields,
            closed: self.closed_on,
            created: self.created_on,
            updated: self.updated_on,
            comments: Default::default(),
        };

        // only handle comments when requested
        if fields.contains(&DataField::Journals) {
            // treat description as a comment
            let mut count = 0;
            if let Some(text) = self.description.take() {
                issue.comments.push(Comment {
                    count,
                    text,
                    user: issue.author.clone().unwrap(),
                    created: issue.created.unwrap(),
                });
            }

            // TODO: handle parsing changes within journal data
            for journal in self.journals {
                if !journal.notes.is_empty() {
                    count += 1;
                    issue.comments.push(Comment {
                        count,
                        text: journal.notes,
                        user: journal.user.name,
                        created: journal.created_on,
                    });
                }
            }
        }

        issue
    }
}

/// Bug fields composed of value arrays.
#[derive(Display, Debug, Eq, PartialEq, Hash, Clone, Copy)]
#[strum(serialize_all = "snake_case")]
pub(crate) enum DataField {
    Attachments,
    Journals,
}

#[derive(Deserialize, Serialize, Debug, PartialEq, Eq)]
pub struct Field {
    id: u64,
    name: String,
}

impl Deref for Field {
    type Target = str;

    fn deref(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for Field {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.name)
    }
}

#[derive(Deserialize, Serialize, Debug)]
pub(crate) struct CustomField {
    name: String,
    value: Value,
}

impl PartialEq for CustomField {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for CustomField {}

impl Hash for CustomField {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
    }
}

impl Borrow<str> for CustomField {
    fn borrow(&self) -> &str {
        &self.name
    }
}

fn deserialize_custom_fields<'de, D>(deserializer: D) -> Result<IndexMap<String, Value>, D::Error>
where
    D: Deserializer<'de>,
{
    let entries = Option::<Vec<CustomField>>::deserialize(deserializer)?.unwrap_or_default();
    Ok(entries
        .into_iter()
        .filter(|f| match &f.value {
            Value::Null => false,
            Value::String(s) => !s.is_empty(),
            Value::Array(a) => !a.is_empty(),
            _ => true,
        })
        .map(|f| (f.name, f.value))
        .collect())
}

#[derive(Deserialize, Serialize, Debug, PartialEq, Eq, Clone)]
pub struct Person {
    id: u64,
    name: String,
}

impl fmt::Display for Person {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.name)
    }
}

#[serde_as]
#[derive(Deserialize, Debug, PartialEq, Eq)]
pub(crate) struct CommentRaw {
    #[serde_as(deserialize_as = "DefaultOnNull")]
    #[serde(default)]
    notes: String,
    user: Person,
    created_on: Timestamp,
}

#[derive(Deserialize, Serialize, Debug, PartialEq, Eq, Clone)]
pub struct Comment {
    /// The number of the comment local to the issue.
    ///
    /// The description is 0, comments start at 1.
    #[serde(default)]
    pub count: u64,
    pub text: String,
    pub user: String,
    pub created: Timestamp,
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

impl RenderSearch<IssueField> for Issue {
    fn render(&self, fields: &[IssueField]) -> String {
        let field_to_string = |field: &IssueField| -> String {
            match field {
                IssueField::Id => format!("{:<8}", self.id),
                IssueField::Assignee => format!("{:<20}", stringify!(self.assigned_to)),
                IssueField::Subject => stringify!(self.subject),
                IssueField::Status => format!("{:<20}", stringify!(self.status)),
                IssueField::Tracker => format!("{:<20}", stringify!(self.tracker)),
                IssueField::Priority => format!("{:<20}", stringify!(self.priority)),
                IssueField::Author => format!("{:<20}", stringify!(self.author)),
                IssueField::Closed => stringify!(self.closed),
                IssueField::Created => stringify!(self.created),
                IssueField::Updated => stringify!(self.updated),
            }
        };

        match fields {
            [] => panic!("no fields defined"),
            [field] => field_to_string(field).trim().to_string(),
            fields => fields.iter().map(field_to_string).join(" "),
        }
    }
}
