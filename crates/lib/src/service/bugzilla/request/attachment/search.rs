use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;

use crate::args::ExistsOrValues;
use crate::service::bugzilla::objects::Attachment;
use crate::service::bugzilla::{BugField, Bugzilla, search};
use crate::template::RequestTemplate;
use crate::time::TimeSpanOrPoint;
use crate::traits::{Merge, RequestPagedStream, RequestSend};

pub use crate::objects::RangeOrValue;
pub use crate::service::bugzilla::search::Match;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Request {
    #[serde(skip)]
    service: Bugzilla,
    #[serde(flatten)]
    pub params: Parameters,
}

impl Request {
    /// Create a new request.
    pub(crate) fn new(service: Bugzilla) -> Self {
        Self {
            service,
            params: Default::default(),
        }
    }
}

impl RequestTemplate for Request {
    type Params = Parameters;
    const TYPE: &'static str = "search";

    fn connection_name(&self) -> Option<&str> {
        self.service.name()
    }

    fn params(&mut self) -> &mut Self::Params {
        &mut self.params
    }
}

/// Attachment search parameters.
#[skip_serializing_none]
#[derive(Deserialize, Serialize, Debug, Default, Clone, PartialEq, Eq)]
pub struct Parameters {
    pub creator: Option<Vec<Vec<Match>>>,
    pub description: Option<Vec<Vec<Match>>>,
    pub filename: Option<Vec<Vec<Match>>>,
    pub ids: Option<Vec<ExistsOrValues<RangeOrValue<i64>>>>,
    pub mime: Option<Vec<Vec<Match>>>,
    pub size: Option<RangeOrValue<u64>>,

    pub created: Option<RangeOrValue<TimeSpanOrPoint>>,
    pub updated: Option<RangeOrValue<TimeSpanOrPoint>>,

    pub obsolete: Option<bool>,
    pub patch: Option<bool>,
    pub private: Option<bool>,
}

impl Parameters {
    fn matches(&self, attachment: &Attachment) -> bool {
        // helper closure to evaluate Vec<Vec<Match>> filters
        let matches_text_filters = |filters: &Option<Vec<Vec<Match>>>, target: &str| {
            filters
                .as_ref()
                .is_none_or(|values| values.iter().any(|x| x.iter().all(|s| s.matches(target))))
        };

        matches_text_filters(&self.creator, &attachment.creator)
            && matches_text_filters(&self.description, &attachment.summary)
            && matches_text_filters(&self.filename, &attachment.file_name)
            && matches_text_filters(&self.mime, &attachment.content_type)
            && self
                .size
                .as_ref()
                .is_none_or(|x| x.matches(&attachment.size.as_u64()))
            && self
                .created
                .as_ref()
                .is_none_or(|x| x.matches(&attachment.created))
            && self
                .updated
                .as_ref()
                .is_none_or(|x| x.matches(&attachment.updated))
            && self
                .obsolete
                .as_ref()
                .is_none_or(|x| x == &attachment.is_obsolete)
            && self
                .patch
                .as_ref()
                .is_none_or(|x| x == &attachment.is_patch)
            && self
                .private
                .as_ref()
                .is_none_or(|x| x == &attachment.is_private)
    }
}

impl Merge for Parameters {
    fn merge(&mut self, other: Self) {
        *self = Self {
            creator: self.creator.merge(other.creator),
            description: self.description.merge(other.description),
            filename: self.filename.merge(other.filename),
            ids: self.ids.merge(other.ids),
            mime: self.mime.merge(other.mime),
            size: self.size.merge(other.size),
            created: self.created.merge(other.created),
            updated: self.updated.merge(other.updated),
            obsolete: self.obsolete.merge(other.obsolete),
            patch: self.patch.merge(other.patch),
            private: self.private.merge(other.private),
        }
    }
}

impl Merge<Parameters> for search::Parameters {
    fn merge(&mut self, other: Parameters) {
        self.attachment_creator = self.attachment_creator.merge(other.creator);
        self.attachment_description = self.attachment_description.merge(other.description);
        self.attachment_filename = self.attachment_filename.merge(other.filename);
        self.ids = self.ids.merge(other.ids);
        self.attachment_mime = self.attachment_mime.merge(other.mime);
        self.attachment_is_obsolete = self.attachment_is_obsolete.merge(other.obsolete);
        self.attachment_is_patch = self.attachment_is_patch.merge(other.patch);
        self.attachment_is_private = self.attachment_is_private.merge(other.private);

        // attachment creation and updating alters a bug's modification time
        self.updated = match (other.created, other.updated) {
            (Some(created), None) => Some(created),
            (None, Some(updated)) => Some(updated),
            // if both are specified ignore the fields for bug searching
            _ => None,
        };
    }
}

impl RequestSend for Request {
    type Output = Vec<Attachment>;

    async fn send(&self) -> crate::Result<Self::Output> {
        // search for bugs with matching attachments
        let mut request = self
            .service
            .search()
            .status(["@all"])
            .fields([BugField::Id]);
        request.params.merge(self.params.clone());
        let bugs = request.send().await?;
        let ids: Vec<_> = bugs.into_iter().map(|b| b.id).collect();

        let mut attachments = vec![];

        // request the attachments from the bugs
        if !ids.is_empty() {
            let request = self
                .service
                .attachment()
                .get_item(ids)
                .data(false)
                .obsolete(self.params.obsolete.unwrap_or_default());
            let data = request.send().await?;
            attachments.extend(
                data.into_iter()
                    .flatten()
                    .filter(|x| self.params.matches(x)),
            );
        }

        Ok(attachments)
    }
}
