use indexmap::IndexMap;
use serde::Deserialize;
use url::Url;

use crate::Error;
use crate::service::bugzilla::Bugzilla;
use crate::service::bugzilla::objects::Attachment;
use crate::traits::{InjectAuth, ParseResponse, RequestSend};

#[derive(Debug)]
pub struct Request {
    service: Bugzilla,

    /// Attachment IDs.
    pub ids: Vec<u64>,

    /// Include attachment data.
    pub data: bool,

    /// Include deleted attachments (raise errors by default).
    pub deleted: bool,
}

impl Request {
    /// Create a new request.
    pub(crate) fn new<I>(service: Bugzilla, ids: I) -> Self
    where
        I: IntoIterator<Item = u64>,
    {
        Self {
            service,
            ids: ids.into_iter().collect(),
            data: true,
            deleted: false,
        }
    }

    /// Generate the URL for the request.
    fn url(&self) -> crate::Result<Url> {
        let id = self
            .ids
            .first()
            .ok_or_else(|| Error::InvalidRequest("no IDs specified".to_string()))?;

        let mut url = self
            .service
            .config()
            .base
            .join(&format!("rest/bug/attachment/{id}"))?;

        // Note that multiple request support is missing from upstream's REST API
        // documentation, but exists in older RPC-based docs.
        for id in self.ids[1..].iter().map(|x| x.to_string()) {
            url.query_pairs_mut().append_pair("attachment_ids", &id);
        }

        if !self.data {
            url.query_pairs_mut().append_pair("exclude_fields", "data");
        }

        Ok(url)
    }

    /// Include attachment data.
    pub fn data(mut self, fetch: bool) -> Self {
        self.data = fetch;
        self
    }

    /// Include deleted attachments.
    pub fn deleted(mut self, value: bool) -> Self {
        self.deleted = value;
        self
    }
}

/// Bugzilla REST API response to an attachment get request.
#[derive(Deserialize, Debug)]
struct Response {
    attachments: IndexMap<u64, Attachment>,
}

impl RequestSend for Request {
    type Output = Vec<Attachment>;

    async fn send(&self) -> crate::Result<Self::Output> {
        let request = self
            .service
            .client()
            .get(self.url()?)
            .auth_optional(&self.service)?;
        let response = request.send().await?;
        let mut data: Response = self.service.parse_response(response).await?;

        let mut attachments = vec![];
        for id in &self.ids {
            // bugzilla doesn't return errors for nonexistent attachment IDs
            let Some(attachment) = data.attachments.swap_remove(id) else {
                return Err(Error::InvalidValue(format!("nonexistent attachment: {id}")));
            };

            // bugzilla doesn't return errors for deleted attachments
            if self.data && !self.deleted && attachment.is_deleted() {
                return Err(Error::InvalidValue(format!("deleted attachment: {id}")));
            }

            attachments.push(attachment);
        }

        Ok(attachments)
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use crate::test::*;

    use super::*;

    #[tokio::test]
    async fn request() {
        let path = TESTDATA_PATH.join("bugzilla");
        let server = TestServer::new().await;
        let service = Bugzilla::new(server.uri()).unwrap();

        // no IDs
        let ids = Vec::<u64>::new();
        let err = service.attachment().get(ids).send().await.unwrap_err();
        assert_matches!(err, Error::InvalidRequest(_));
        assert_err_re!(err, "no IDs specified");

        // nonexistent
        server
            .respond(200, path.join("attachment/get/nonexistent.json"))
            .await;
        let err = service.attachment().get([1]).send().await.unwrap_err();
        assert_matches!(err, Error::InvalidValue(_));
        assert_err_re!(err, "nonexistent attachment: 1");

        server.reset().await;

        // deleted
        server
            .respond(200, path.join("attachment/get/deleted.json"))
            .await;
        let err = service.attachment().get([21]).send().await.unwrap_err();
        assert_matches!(err, Error::InvalidValue(_));
        assert_err_re!(err, "deleted attachment: 21");

        // deleted but allowed
        let attachment = &service
            .attachment()
            .get([21])
            .deleted(true)
            .send()
            .await
            .unwrap()[0];
        assert!(attachment.is_deleted());
        assert!(attachment.is_obsolete);

        server.reset().await;

        // invalid response
        server
            .respond(200, path.join("attachment/get/invalid.json"))
            .await;
        let err = service.attachment().get([123]).send().await.unwrap_err();
        assert_matches!(err, Error::InvalidResponse(_));
        assert_err_re!(
            err,
            "invalid type: boolean `false`, expected an integer 0 or 1"
        );

        server.reset().await;

        // single without data
        server
            .respond(200, path.join("attachment/get/single-without-data.json"))
            .await;
        let attachment = &service
            .attachment()
            .get([123])
            .data(false)
            .send()
            .await
            .unwrap()[0];
        assert!(attachment.is_empty());

        server.reset().await;

        // single with plain text data
        server
            .respond(200, path.join("attachment/get/single-plain-text.json"))
            .await;
        let attachment = &service.attachment().get([123]).send().await.unwrap()[0];
        assert_eq!(attachment.id, 123);
        assert_eq!(attachment.bug_id, 321);
        assert_eq!(attachment.file_name, "test.txt");
        assert_eq!(attachment.summary, "test.txt");
        assert_eq!(attachment.size, 8_u64);
        assert_eq!(attachment.creator, "person");
        assert_eq!(attachment.content_type, "text/plain");
        assert!(!attachment.is_private);
        assert!(!attachment.is_obsolete);
        assert!(!attachment.is_patch);
        assert_eq!(attachment.created.to_string(), "2024-02-19T08:35:02Z");
        assert_eq!(attachment.updated.to_string(), "2024-02-19T08:35:02Z");
        assert!(attachment.flags.is_empty());
        assert_eq!(String::from_utf8_lossy(attachment.as_ref()), "bugbite\n");

        server.reset().await;

        // multiple with plain text data
        server
            .respond(200, path.join("attachment/get/multiple-plain-text.json"))
            .await;
        let ids = [123, 124];
        let attachments = &service.attachment().get(ids).send().await.unwrap();
        assert_ordered_eq!(attachments.iter().map(|x| x.id), ids);
    }
}
