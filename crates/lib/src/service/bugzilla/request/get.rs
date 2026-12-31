use serde::Deserialize;
use url::Url;

use crate::Error;
use crate::service::bugzilla::Bugzilla;
use crate::service::bugzilla::objects::Bug;
use crate::traits::{InjectAuth, ParseResponse, RequestSend};

use super::{attachment, comment, history};

impl Bugzilla {
    /// Create a request to get the specified bugs.
    pub fn get<I>(&self, ids: I) -> Request
    where
        I: IntoIterator,
        I::Item: std::fmt::Display,
    {
        Request::new(self.clone(), ids)
    }
}

#[derive(Debug)]
pub struct Request {
    service: Bugzilla,
    pub ids: Vec<String>,
    attachments: Option<attachment::get_item::Request>,
    comments: Option<comment::get_item::Request>,
    history: Option<history::Request>,
}

impl Request {
    pub(crate) fn new<I>(service: Bugzilla, ids: I) -> Self
    where
        I: IntoIterator,
        I::Item: std::fmt::Display,
    {
        Self {
            service,
            ids: ids.into_iter().map(|s| s.to_string()).collect(),
            attachments: None,
            comments: None,
            history: None,
        }
    }

    fn url(&self) -> crate::Result<Url> {
        let id = self
            .ids
            .first()
            .ok_or_else(|| Error::InvalidRequest("no IDs specified".to_string()))?;

        let mut url = self.service.config().base.join(&format!("rest/bug/{id}"))?;

        // Note that multiple request support is missing from upstream's REST API
        // documentation, but exists in older RPC-based docs.
        for id in &self.ids[1..] {
            url.query_pairs_mut().append_pair("ids", id);
        }

        // include personal tags
        url.query_pairs_mut()
            .append_pair("include_fields", "_default,tags");

        // drop useless token that is injected for authenticated requests
        url.query_pairs_mut()
            .append_pair("exclude_fields", "update_token");

        Ok(url)
    }

    /// Enable or disable fetching attachments.
    pub fn attachments(mut self, fetch: bool) -> Self {
        if fetch {
            self.attachments = Some(self.service.attachment().get_item(&self.ids).data(false));
        }
        self
    }

    /// Enable or disable fetching comments.
    pub fn comments(mut self, fetch: bool) -> Self {
        if fetch {
            self.comments = Some(self.service.comment().get_item(&self.ids));
        }
        self
    }

    /// Enable or disable fetching changes.
    pub fn history(mut self, fetch: bool) -> Self {
        if fetch {
            self.history = Some(self.service.history(&self.ids));
        }
        self
    }
}

#[derive(Deserialize, Debug)]
struct Response {
    bugs: Vec<Bug>,
}

impl RequestSend for Request {
    type Output = Vec<Bug>;

    async fn send(&self) -> crate::Result<Self::Output> {
        let request = self
            .service
            .client()
            .get(self.url()?)
            .auth_optional(&self.service)?;

        // send data requests
        let attachments = self.attachments.as_ref().map(|r| r.send());
        let comments = self.comments.as_ref().map(|r| r.send());
        let history = self.history.as_ref().map(|r| r.send());

        let response = request.send().await?;
        let data: Response = self.service.parse_response(response).await?;

        // parse data requests
        let mut attachments = match attachments {
            Some(f) => f.await?.into_iter(),
            None => Vec::new().into_iter(),
        };
        let mut comments = match comments {
            Some(f) => f.await?.into_iter(),
            None => Vec::new().into_iter(),
        };
        let mut history = match history {
            Some(f) => f.await?.into_iter(),
            None => Vec::new().into_iter(),
        };

        let mut bugs = vec![];
        for mut bug in data.bugs {
            bug.attachments = attachments.next().unwrap_or_default();
            bug.comments = comments.next().unwrap_or_default();
            bug.history = history.next().unwrap_or_default();
            bugs.push(bug);
        }

        if bugs.iter().any(|b| !b.custom_fields.is_empty()) {
            let _ = self.service.cache().fields().await;
        }

        Ok(bugs)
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
        let ids = Vec::<u32>::new();
        let err = service.get(ids).send().await.unwrap_err();
        assert_matches!(err, Error::InvalidRequest(_));
        assert_err_re!(err, "no IDs specified");

        // nonexistent bug
        server
            .respond(404, path.join("errors/nonexistent-bug.json"))
            .await;
        let err = service.get([1]).send().await.unwrap_err();
        assert_matches!(err, Error::Service(_));
        assert_err_re!(err, "bugzilla: Bug #1 does not exist.");

        server.reset().await;

        // invalid response
        server.respond(200, path.join("get/invalid.json")).await;
        let err = service.get([1]).send().await.unwrap_err();
        assert_matches!(err, Error::InvalidResponse(_));
        assert_err_re!(err, "missing field `bugs` at line 3 column 1");

        server.reset().await;

        // single bug
        server.respond(200, path.join("get/single-bug.json")).await;
        let ids = [1];
        let bugs = service.get(ids).send().await.unwrap();
        assert_ordered_eq!(bugs.iter().map(|x| x.id), ids);

        server.reset().await;

        // multiple bugs
        server
            .respond(200, path.join("get/multiple-bugs.json"))
            .await;
        let ids = [12345, 23456, 34567];
        let bugs = service.get(ids).send().await.unwrap();
        assert_ordered_eq!(bugs.iter().map(|x| x.id), ids);
    }
}
