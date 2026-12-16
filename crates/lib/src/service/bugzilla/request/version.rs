use serde::Deserialize;

use crate::service::bugzilla::Bugzilla;
use crate::traits::{InjectAuth, ParseResponse, RequestSend};

impl Bugzilla {
    /// Create a request to get the Bugzilla service version.
    pub fn version(&self) -> Request {
        Request::new(self.clone())
    }
}

#[derive(Debug)]
pub struct Request {
    service: Bugzilla,
}

impl Request {
    pub(crate) fn new(service: Bugzilla) -> Self {
        Self { service }
    }
}

#[derive(Deserialize, Debug)]
struct Response {
    version: String,
}

impl RequestSend for Request {
    type Output = String;

    async fn send(&self) -> crate::Result<Self::Output> {
        let url = self.service.config().base.join("rest/version")?;
        let request = self
            .service
            .client()
            .get(url)
            .auth_optional(&self.service)?;
        let response = request.send().await?;
        let data: Response = self.service.parse_response(response).await?;
        Ok(data.version)
    }
}
