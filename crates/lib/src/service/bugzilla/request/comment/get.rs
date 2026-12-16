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

    /// Comment IDs.
    pub ids: Vec<u64>,
}

impl Request {
    pub(crate) fn new<I>(service: Bugzilla, ids: I) -> Self
    where
        I: IntoIterator<Item = u64>,
    {
        Self {
            service,
            ids: ids.into_iter().collect(),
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
            .join(&format!("rest/bug/comment/{id}"))?;

        // Note that multiple request support is missing from upstream's REST API
        // documentation, but exists in older RPC-based docs.
        for id in self.ids[1..].iter().map(|x| x.to_string()) {
            url.query_pairs_mut().append_pair("comment_ids", &id);
        }

        Ok(url)
    }
}

/// Bugzilla REST API response to a comment get request.
///
/// https://bugzilla.readthedocs.io/en/latest/api/core/v1/comment.html#get-comments
#[derive(Deserialize, Debug)]
struct Response {
    comments: IndexMap<u64, Comment>,
}

impl RequestSend for Request {
    type Output = Vec<Comment>;

    async fn send(&self) -> crate::Result<Self::Output> {
        let request = self
            .service
            .client()
            .get(self.url()?)
            .auth_optional(&self.service)?;
        let response = request.send().await?;
        let data: Response = self.service.parse_response(response).await?;
        let comments = data.comments.into_values().collect();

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
        let server = TestServer::new().await;
        let service = Bugzilla::new(server.uri()).unwrap();

        // no IDs
        let ids = Vec::<u64>::new();
        let err = service.comment().get(ids).send().await.unwrap_err();
        assert_matches!(err, Error::InvalidRequest(_));
        assert_err_re!(err, "no IDs specified");
    }
}
