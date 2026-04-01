use http::Uri;
use http_body_util::BodyExt;
use hyper_rustls::HttpsConnector;
use hyper_util::{
    client::legacy::{Client as LegacyClient, connect::HttpConnector},
    rt::TokioExecutor,
};

use super::provider;
use crate::{
    error::AppError,
    llm::{LlmRequest, LlmRequestReturning},
};

pub type ForwardedResponse = http::Response<hyper::body::Incoming>;
type InnerClient = LegacyClient<HttpsConnector<HttpConnector>, String>;

/// A client for making requests to the upstream server.
#[derive(Clone)]
pub struct Client(InnerClient);

impl Client {
    /// Creates a new client.
    ///
    /// # Errors
    ///
    /// Returns an error if the HTTPS connector fails to be created.
    pub fn new() -> Result<Self, std::io::Error> {
        let https = hyper_rustls::HttpsConnectorBuilder::new()
            .with_native_roots()?
            .https_or_http()
            .enable_http1()
            .build();
        let inner = LegacyClient::<(), ()>::builder(TokioExecutor::new()).build(https);

        Ok(Client(inner))
    }

    /// Executes an LLM request, returning the raw HTTP response.
    pub(super) async fn execute_raw<Req: LlmRequest>(
        &self,
        request_token: provider::ProviderRequestToken,
        request: Req,
    ) -> Result<ForwardedResponse, AppError> {
        let url = request_token.base_url.join(Req::get_endpoint())?;

        let new_uri = Uri::try_from(url.as_str())?;

        let body = match Req::get_method() {
            method if method == http::Method::GET => String::new(),
            method if method == http::Method::POST => serde_json::to_string(&request)?,
            _ => {
                return Err(AppError::UnsupportedMethod);
            }
        };

        tracing::debug!("request body: {body}");

        let request = hyper::Request::builder()
            .method(Req::get_method())
            .uri(new_uri)
            .header(
                "Authorization",
                format!("Bearer {}", request_token.api_key.consume()),
            )
            .header("Content-Type", "application/json")
            .body(body)?;

        let response = self.0.request(request).await?;

        Ok(response)
    }

    /// Executes an LLM request, returning the parsed response.
    pub(super) async fn execute<Req: LlmRequestReturning>(
        &self,
        request_token: provider::ProviderRequestToken,
        request: Req,
    ) -> Result<Req::Returning, AppError> {
        let raw_output = self
            .execute_raw(request_token, /*overrides,*/ request)
            .await?;

        let body = raw_output.collect().await?.to_bytes();
        let parsed_output = serde_json::from_slice(&body)?;

        Ok(parsed_output)
    }
}
