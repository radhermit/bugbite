use indexmap::IndexMap;
use serde::Deserialize;
use url::Url;

use crate::Error;
use crate::service::bugzilla::Bugzilla;
use crate::service::bugzilla::objects::Comment;
use crate::traits::{InjectAuth, ParseResponse, RequestSend};

#[derive(Debug)]
pub struct Request {
    service: Bugzilla,

    /// Bug IDs or aliases to fetch comments from.
    pub ids: Vec<String>,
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
        }
    }

    fn url(&self) -> crate::Result<Url> {
        let id = self
            .ids
            .first()
            .ok_or_else(|| Error::InvalidRequest("no IDs specified".to_string()))?;

        let mut url = self
            .service
            .config()
            .base
            .join(&format!("rest/bug/{id}/comment"))?;

        // Note that multiple request support is missing from upstream's REST API
        // documentation, but exists in older RPC-based docs.
        for id in &self.ids[1..] {
            url.query_pairs_mut().append_pair("ids", id);
        }

        Ok(url)
    }
}

#[derive(Deserialize, Debug)]
struct BugComments {
    comments: Vec<Comment>,
}

/// Bugzilla REST API response to a comment get request.
///
/// https://bugzilla.readthedocs.io/en/latest/api/core/v1/comment.html#get-comments
#[derive(Deserialize, Debug)]
struct Response {
    bugs: IndexMap<u64, BugComments>,
}

impl RequestSend for Request {
    type Output = Vec<Vec<Comment>>;

    async fn send(&self) -> crate::Result<Self::Output> {
        let request = self
            .service
            .client()
            .get(self.url()?)
            .auth_optional(&self.service)?;
        let response = request.send().await?;
        let data: Response = self.service.parse_response(response).await?;

        let mut comments = vec![];
        for bug in data.bugs.into_values() {
            comments.push(bug.comments);
        }

        Ok(comments)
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
        let err = service.comment().get_item(ids).send().await.unwrap_err();
        assert_matches!(err, Error::InvalidRequest(_));
        assert_err_re!(err, "no IDs specified");

        server.reset().await;
        server
            .respond(200, path.join("comment/get/multiple-bugs.json"))
            .await;

        let comments = service.comment().get_item([1, 2]).send().await.unwrap();
        assert_eq!(comments.len(), 2);
        assert_eq!(comments[0].len(), 2);
        assert_eq!(comments[1].len(), 1);

        server.reset().await;
        server
            .respond(200, path.join("comment/get/single-bug.json"))
            .await;

        let comments = service.comment().get_item([1]).send().await.unwrap();
        assert_ordered_eq!(comments[0].iter().map(|x| x.id), [1, 2, 3, 4, 5, 6, 7]);
    }
}
