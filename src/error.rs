use axum::response::{IntoResponse, Response};
use http::StatusCode;
use thiserror::Error;
use tracing::{error, info};

use crate::auth;

/// The errors returned by this application.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum AppError {
    #[error("provider not found")]
    ProviderNotFound,
    #[error("custom model not found")]
    CustomModelNotFound,
    #[error("(de)serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),
    #[error("uri error: {0}")]
    UriError(#[from] http::uri::InvalidUri),
    #[error("url error: {0}")]
    UrlError(#[from] url::ParseError),
    #[error("not found")]
    NotFound,
    #[error("request error: {0}")]
    RequestError(#[from] hyper_util::client::legacy::Error),
    #[error("hyper error: {0}")]
    HyperError(#[from] hyper::Error),
    #[error("http error: {0}")]
    HttpError(#[from] http::Error),
    #[error("unsupported method")]
    UnsupportedMethod,
    #[error("unauthorized: {0}")]
    Unauthorized(#[from] auth::AuthError),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status_code = match self {
            AppError::ProviderNotFound
            | AppError::CustomModelNotFound
            | AppError::HttpError(_)
            | AppError::UriError(_)
            | AppError::UrlError(_)
            | AppError::UnsupportedMethod => {
                info!("bad request: {:?}", self);
                StatusCode::BAD_REQUEST
            }

            AppError::Unauthorized(_) => StatusCode::UNAUTHORIZED,

            AppError::HyperError(_) => {
                info!("bad gateway: {:?}", self);
                StatusCode::BAD_GATEWAY
            }

            AppError::SerializationError(_) | AppError::RequestError(_) => {
                error!("internal server error: {:?}", self);
                StatusCode::INTERNAL_SERVER_ERROR
            }

            AppError::NotFound => StatusCode::NOT_FOUND,
        };

        let body = self.to_string();

        (status_code, body).into_response()
    }
}

/// Fallback handler.
#[expect(
    clippy::unused_async,
    reason = "the axum API requires that handlers are `async`"
)]
pub async fn not_found() -> AppError {
    AppError::NotFound
}
