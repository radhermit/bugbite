use std::borrow::Cow;
use std::hash::Hash;
use std::ops::Deref;
use std::path::PathBuf;
use std::str::FromStr;
use std::{fmt, fs};

use indexmap::{IndexMap, IndexSet};
use itertools::Itertools;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_with::{DeserializeFromStr, SerializeDisplay, skip_serializing_none};
use strum::Display;
use url::Url;

use crate::Error;
pub use crate::objects::SetChange;
use crate::objects::{Range, SetChanges};
use crate::serde::comma_space_separated;
pub use crate::service::bugzilla::Bugzilla;
pub use crate::service::bugzilla::objects::FlagChange;
use crate::template::RequestTemplate;
use crate::traits::{Contains, InjectAuth, Merge, ParseResponse, RequestSend};

impl Bugzilla {
    /// Create a request to update the specified bugs.
    pub fn update<I>(&self, ids: I) -> Request
    where
        I: IntoIterator,
        I::Item: std::fmt::Display,
    {
        Request::new(self.clone(), ids)
    }
}

#[derive(DeserializeFromStr, SerializeDisplay, Debug, PartialEq, Eq, Clone)]
pub enum RangeOrSet<T: FromStr + PartialOrd + Eq + Hash> {
    Range(Range<T>),
    Set(IndexSet<T>),
}

impl<T> FromStr for RangeOrSet<T>
where
    T: FromStr + PartialOrd + Eq + Hash,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    type Err = crate::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Ok(value) = s.parse() {
            Ok(Self::Range(value))
        } else {
            let mut set = IndexSet::new();
            for x in s.split(',') {
                let value = x
                    .parse()
                    .map_err(|e| Error::InvalidValue(format!("invalid value: {e}")))?;
                set.insert(value);
            }
            Ok(Self::Set(set))
        }
    }
}

impl<T: fmt::Display + FromStr + PartialOrd + Eq + Hash> fmt::Display for RangeOrSet<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Range(value) => value.fmt(f),
            Self::Set(values) => write!(f, "{}", values.into_iter().join(",")),
        }
    }
}

impl<T: FromStr + PartialOrd + Eq + Hash> Contains<T> for RangeOrSet<T> {
    fn contains(&self, obj: &T) -> bool {
        match self {
            Self::Range(value) => value.contains(obj),
            Self::Set(value) => value.contains(obj),
        }
    }
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Request {
    #[serde(skip)]
    service: Bugzilla,
    #[serde(skip)]
    pub ids: Vec<String>,
    #[serde(flatten)]
    pub params: Parameters,
}

/// Changes made to a specific bug field.
#[derive(Deserialize, Serialize, Debug, Eq, PartialEq, Hash, Clone)]
pub struct BugChange {
    #[serde(deserialize_with = "comma_space_separated")]
    pub added: Vec<String>,
    #[serde(deserialize_with = "comma_space_separated")]
    pub removed: Vec<String>,
}

impl fmt::Display for BugChange {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let removed = self.removed.join(", ");
        let added = self.added.join(", ");
        match (removed.is_empty(), added.is_empty()) {
            (false, false) => write!(f, "{removed} -> {added}"),
            (false, true) => write!(f, "-{removed}"),
            (true, false) => write!(f, "+{added}"),
            (true, true) => panic!("invalid BugChange"),
        }
    }
}

/// Changes made to a bug.
#[derive(Deserialize, Serialize, Debug, Eq, PartialEq, Clone)]
pub struct BugUpdate {
    pub id: u64,
    #[serde(rename = "last_change_time")]
    pub time: Timestamp,
    #[serde(skip)]
    pub comment: Option<String>,
    pub changes: IndexMap<String, BugChange>,
}

impl fmt::Display for BugUpdate {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(f, "=== Bug #{} ===", self.id)?;
        write!(f, "--- Updated fields ---")?;
        if !self.changes.is_empty() {
            for (name, change) in &self.changes {
                write!(f, "\n{name}: {change}")?;
            }
        } else {
            write!(f, "\nNone")?;
        }

        if let Some(comment) = self.comment.as_ref() {
            write!(f, "\n--- Added comment ---")?;
            write!(f, "\n{comment}")?;
        }

        Ok(())
    }
}

/// Bugzilla REST API response to a bug update request.
#[derive(Deserialize, Debug)]
struct Response {
    bugs: Vec<BugUpdate>,
}

impl RequestSend for Request {
    type Output = Vec<BugUpdate>;

    async fn send(&self) -> crate::Result<Self::Output> {
        let url = self.url()?;
        let params = self.encode().await?;
        let request = self
            .service
            .client()
            .put(url)
            .json(&params)
            .auth(&self.service)?;
        let response = request.send().await?;
        let mut data: Response = self.service.parse_response(response).await?;

        if let Some(comment) = &params.comment {
            for change in data.bugs.iter_mut() {
                change.comment = Some(comment.body.to_string());
            }
        }

        Ok(data.bugs)
    }
}

impl RequestTemplate for Request {
    type Params = Parameters;
    const TYPE: &'static str = "update";

    fn connection_name(&self) -> Option<&str> {
        self.service.name()
    }

    fn params(&mut self) -> &mut Self::Params {
        &mut self.params
    }
}

impl Request {
    pub(crate) fn new<I>(service: Bugzilla, ids: I) -> Self
    where
        I: IntoIterator,
        I::Item: fmt::Display,
    {
        Self {
            service,
            ids: ids.into_iter().map(|s| s.to_string()).collect(),
            params: Default::default(),
        }
    }

    fn url(&self) -> crate::Result<Url> {
        let id = self
            .ids
            .first()
            .ok_or_else(|| Error::InvalidRequest("no IDs specified".to_string()))?;
        let url = self.service.config().base.join(&format!("rest/bug/{id}"))?;
        Ok(url)
    }

    fn parse_id_to_url<'a>(&'a self, value: &'a str) -> Cow<'a, str> {
        if let Ok(id) = value.parse::<u64>() {
            Cow::Owned(self.service.item_url(id))
        } else {
            Cow::Borrowed(value)
        }
    }

    /// Encode parameters into the form required for the request.
    async fn encode(&self) -> crate::Result<RequestParameters<'_>> {
        // verify parameters exist
        if self.params == Parameters::default() {
            return Err(Error::EmptyParams);
        }

        // validate custom fields against cached service metadata
        if !self.params.custom_fields.is_empty() {
            let registered = self.service.cache().custom_fields().await?;
            for name in self.params.custom_fields.keys() {
                if !registered.contains(name.as_str()) {
                    return Err(Error::InvalidValue(format!("unknown custom field: {name}")));
                }
            }
        }

        let (assigned_to, reset_assigned_to) = match self.params.assignee.as_deref() {
            Some("") => (None, Some(true)),
            Some(user) => (Some(self.service.replace_user_alias(user)), None),
            None => (None, None),
        };

        let (qa_contact, reset_qa_contact) = match self.params.qa.as_deref() {
            Some("") => (None, Some(true)),
            Some(user) => (Some(self.service.replace_user_alias(user)), None),
            None => (None, None),
        };

        let cc = self.params.cc.as_ref().map(|values| {
            values
                .iter()
                .map(|c| match c {
                    SetChange::Add(value) => SetChange::Add(self.service.replace_user_alias(value)),
                    SetChange::Remove(value) => {
                        SetChange::Remove(self.service.replace_user_alias(value))
                    }
                    SetChange::Set(value) => SetChange::Set(self.service.replace_user_alias(value)),
                })
                .collect()
        });

        let comment = if let Some(value) = self.params.comment.as_deref() {
            Some(Comment {
                body: Cow::Borrowed(value),
                is_private: self.params.comment_is_private.unwrap_or_default(),
            })
        } else if let Some(path) = &self.params.comment_from {
            let data = fs::read_to_string(path).map_err(|e| {
                Error::InvalidValue(format!(
                    "failed reading comment file: {}: {e}",
                    path.display()
                ))
            })?;
            if data.trim().is_empty() {
                return Err(Error::InvalidValue(format!(
                    "empty comment file: {}",
                    path.display()
                )));
            }
            Some(Comment {
                body: Cow::Owned(data),
                is_private: self.params.comment_is_private.unwrap_or_default(),
            })
        } else {
            None
        };

        let comment_is_private = if let Some(value) = &self.params.comment_privacy {
            if self.ids.len() > 1 {
                return Err(Error::InvalidValue(
                    "can't toggle comment privacy for multiple bugs".to_string(),
                ));
            }

            let comments = self
                .service
                .comment()
                .get_item([&self.ids[0]])
                .send()
                .await?
                .into_iter()
                .next()
                .expect("invalid comments response");

            let map: IndexMap<u64, bool> = comments
                .into_iter()
                .filter(|c| value.range_or_set.contains(&c.count))
                .map(|c| (c.id, value.is_private.unwrap_or(!c.is_private)))
                .collect();

            (!map.is_empty()).then_some(map)
        } else {
            None
        };

        let see_also = self.params.see_also.as_ref().map(|values| {
            values
                .iter()
                .map(|x| match x {
                    SetChange::Add(value) => SetChange::Add(self.parse_id_to_url(value)),
                    SetChange::Remove(value) => SetChange::Remove(self.parse_id_to_url(value)),
                    SetChange::Set(value) => SetChange::Set(self.parse_id_to_url(value)),
                })
                .collect()
        });

        Ok(RequestParameters {
            ids: &self.ids,
            alias: self.params.alias.as_ref().map(|x| x.iter().collect()),
            assigned_to,
            blocks: self.params.blocks.as_ref().map(|x| x.iter().collect()),
            cc,
            comment,
            comment_is_private,
            component: self.params.component.as_deref(),
            depends_on: self.params.depends.as_ref().map(|x| x.iter().collect()),
            dupe_of: self.params.duplicate_of,
            flags: self.params.flags.as_deref(),
            groups: self.params.groups.as_ref().map(|x| x.iter().collect()),
            keywords: self.params.keywords.as_ref().map(|x| x.iter().collect()),
            op_sys: self.params.os.as_deref(),
            platform: self.params.platform.as_deref(),
            priority: self.params.priority.as_deref(),
            product: self.params.product.as_deref(),
            qa_contact,
            reset_assigned_to,
            reset_qa_contact,
            resolution: self.params.resolution.as_deref(),
            see_also,
            severity: self.params.severity.as_deref(),
            status: self.params.status.as_deref(),
            summary: self.params.summary.as_deref(),
            target_milestone: self.params.target.as_deref(),
            url: self.params.url.as_deref(),
            version: self.params.version.as_deref(),
            whiteboard: self.params.whiteboard.as_deref(),
            custom_fields: &self.params.custom_fields,
        })
    }
}

/// Tri-state boolean logic that supports (de)serialization.
#[derive(DeserializeFromStr, SerializeDisplay, Display, Debug, PartialEq, Eq, Clone, Copy)]
#[strum(serialize_all = "kebab-case")]
pub enum TriBool {
    False,
    True,
    None,
}

impl FromStr for TriBool {
    type Err = crate::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "false" => Ok(Self::False),
            "true" => Ok(Self::True),
            "none" => Ok(Self::None),
            _ => Err(Error::InvalidValue(format!("invalid TriBool value: {s}"))),
        }
    }
}

impl Deref for TriBool {
    type Target = Option<bool>;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::False => &Some(false),
            Self::True => &Some(true),
            Self::None => &None,
        }
    }
}

#[derive(DeserializeFromStr, SerializeDisplay, Debug, PartialEq, Eq, Clone)]
pub struct CommentPrivacy<T: FromStr + PartialOrd + Eq + Hash> {
    raw: String,
    range_or_set: RangeOrSet<T>,
    is_private: TriBool,
}

impl<T> FromStr for CommentPrivacy<T>
where
    T: FromStr + PartialOrd + Eq + Hash,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    type Err = crate::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (range_or_set, is_private) = if let Some((ids, value)) = s.split_once(':') {
            (ids.parse()?, value.parse()?)
        } else {
            (s.parse()?, TriBool::None)
        };

        Ok(Self {
            raw: s.to_string(),
            range_or_set,
            is_private,
        })
    }
}

impl<T: FromStr + PartialOrd + Eq + Hash> fmt::Display for CommentPrivacy<T> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.raw.fmt(f)
    }
}

/// Bug update parameters.
#[skip_serializing_none]
#[derive(Deserialize, Serialize, Debug, Default, Clone, PartialEq, Eq)]
pub struct Parameters {
    pub alias: Option<Vec<SetChange<String>>>,
    pub assignee: Option<String>,
    pub blocks: Option<Vec<SetChange<u64>>>,
    pub cc: Option<Vec<SetChange<String>>>,
    pub comment: Option<String>,
    pub comment_from: Option<PathBuf>,
    pub comment_is_private: Option<bool>,
    pub comment_privacy: Option<CommentPrivacy<usize>>,
    pub component: Option<String>,
    pub depends: Option<Vec<SetChange<u64>>>,
    pub duplicate_of: Option<u64>,
    pub flags: Option<Vec<FlagChange>>,
    pub groups: Option<Vec<SetChange<String>>>,
    pub keywords: Option<Vec<SetChange<String>>>,
    pub os: Option<String>,
    pub platform: Option<String>,
    pub priority: Option<String>,
    pub product: Option<String>,
    pub qa: Option<String>,
    pub resolution: Option<String>,
    pub see_also: Option<Vec<SetChange<String>>>,
    pub severity: Option<String>,
    pub status: Option<String>,
    pub summary: Option<String>,
    pub target: Option<String>,
    pub url: Option<String>,
    pub version: Option<String>,
    pub whiteboard: Option<String>,

    #[serde(flatten, default, skip_serializing_if = "IndexMap::is_empty")]
    pub custom_fields: IndexMap<String, serde_json::Value>,
}

impl Merge for Parameters {
    fn merge(&mut self, other: Self) {
        *self = Self {
            alias: self.alias.merge(other.alias),
            assignee: self.assignee.merge(other.assignee),
            blocks: self.blocks.merge(other.blocks),
            cc: self.cc.merge(other.cc),
            comment: self.comment.merge(other.comment),
            comment_from: self.comment_from.merge(other.comment_from),
            comment_is_private: self.comment_is_private.merge(other.comment_is_private),
            comment_privacy: self.comment_privacy.merge(other.comment_privacy),
            component: self.component.merge(other.component),
            depends: self.depends.merge(other.depends),
            duplicate_of: self.duplicate_of.merge(other.duplicate_of),
            flags: self.flags.merge(other.flags),
            groups: self.groups.merge(other.groups),
            keywords: self.keywords.merge(other.keywords),
            os: self.os.merge(other.os),
            platform: self.platform.merge(other.platform),
            priority: self.priority.merge(other.priority),
            product: self.product.merge(other.product),
            qa: self.qa.merge(other.qa),
            resolution: self.resolution.merge(other.resolution),
            see_also: self.see_also.merge(other.see_also),
            status: self.status.merge(other.status),
            severity: self.severity.merge(other.severity),
            target: self.target.merge(other.target),
            summary: self.summary.merge(other.summary),
            url: self.url.merge(other.url),
            version: self.version.merge(other.version),
            whiteboard: self.whiteboard.merge(other.whiteboard),
            custom_fields: self.custom_fields.merge(other.custom_fields),
        }
    }
}

#[skip_serializing_none]
#[derive(Serialize)]
struct Changes<T> {
    add: Option<Vec<T>>,
    remove: Option<Vec<T>>,
}

impl<T> FromIterator<SetChange<T>> for Changes<T> {
    fn from_iter<I: IntoIterator<Item = SetChange<T>>>(iterable: I) -> Self {
        let (mut add, mut remove) = (vec![], vec![]);
        for change in iterable {
            match change {
                SetChange::Add(value) | SetChange::Set(value) => add.push(value),
                SetChange::Remove(value) => remove.push(value),
            }
        }

        Self {
            add: Some(add),
            remove: Some(remove),
        }
    }
}

impl<'a, T> FromIterator<&'a SetChange<T>> for Changes<&'a T> {
    fn from_iter<I: IntoIterator<Item = &'a SetChange<T>>>(iterable: I) -> Self {
        let (mut add, mut remove) = (vec![], vec![]);
        for change in iterable {
            match change {
                SetChange::Add(value) | SetChange::Set(value) => add.push(value),
                SetChange::Remove(value) => remove.push(value),
            }
        }

        Self {
            add: Some(add),
            remove: Some(remove),
        }
    }
}

/// Comment field for bug update request parameters.
#[derive(Serialize)]
struct Comment<'a> {
    body: Cow<'a, str>,
    is_private: bool,
}

/// Internal bug update request parameters.
#[skip_serializing_none]
#[derive(Serialize)]
struct RequestParameters<'a> {
    ids: &'a [String],
    alias: Option<SetChanges<&'a String>>,
    assigned_to: Option<&'a str>,
    blocks: Option<SetChanges<&'a u64>>,
    cc: Option<Changes<&'a str>>,
    comment: Option<Comment<'a>>,
    comment_is_private: Option<IndexMap<u64, bool>>,
    component: Option<&'a str>,
    depends_on: Option<SetChanges<&'a u64>>,
    dupe_of: Option<u64>,
    flags: Option<&'a [FlagChange]>,
    groups: Option<Changes<&'a String>>,
    keywords: Option<SetChanges<&'a String>>,
    op_sys: Option<&'a str>,
    platform: Option<&'a str>,
    priority: Option<&'a str>,
    product: Option<&'a str>,
    qa_contact: Option<&'a str>,
    reset_assigned_to: Option<bool>,
    reset_qa_contact: Option<bool>,
    resolution: Option<&'a str>,
    see_also: Option<Changes<Cow<'a, str>>>,
    severity: Option<&'a str>,
    status: Option<&'a str>,
    summary: Option<&'a str>,
    target_milestone: Option<&'a str>,
    url: Option<&'a str>,
    version: Option<&'a str>,
    whiteboard: Option<&'a str>,

    #[serde(flatten, default, skip_serializing_if = "IndexMap::is_empty")]
    custom_fields: &'a IndexMap<String, serde_json::Value>,
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use crate::test::*;

    use super::*;

    #[tokio::test]
    async fn request() {
        let server = TestServer::new().await;
        let service = Bugzilla::new(server.uri()).unwrap();

        // no IDs
        let ids = Vec::<u32>::new();
        let err = service.update(ids).send().await.unwrap_err();
        assert_matches!(err, Error::InvalidRequest(_));
        assert_err_re!(err, "no IDs specified");

        // empty params
        let err = service.update([1]).send().await.unwrap_err();
        assert_matches!(err, Error::EmptyParams);
    }
}
