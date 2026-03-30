use std::{collections::HashMap, str::FromStr};

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use http::{HeaderMap, HeaderValue};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::{error::AppError, state::AppState};

/// Stores API keys and their associated permissions.
pub struct ApiKeyStore {
    keys: HashMap<ApiKey, Permissions>,
}

impl FromIterator<AccessKeyConfig> for ApiKeyStore {
    fn from_iter<T: IntoIterator<Item = AccessKeyConfig>>(iter: T) -> Self {
        Self {
            keys: iter
                .into_iter()
                .map(|AccessKeyConfig { key, permissions }| (key, permissions))
                .collect(),
        }
    }
}

impl ApiKeyStore {
    /// Gets the permissions for a given API key, if it exists.
    pub fn get(&self, key: &ApiKey) -> Option<&Permissions> {
        self.keys.get(key)
    }
}

/// Configuration for an access key, including the key itself and its permissions.
/// Deserialized from configuration file on startup.
#[derive(Debug, Serialize, Deserialize)]
pub struct AccessKeyConfig {
    key: ApiKey,
    permissions: Permissions,
}

/// An API key used for authentication.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ApiKey {
    pub key: Uuid,
}

/// Permissions for an API key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Permissions {
    is_admin: bool,
}

impl Permissions {
    /// Requires that the API key has admin permissions.
    ///
    /// # Errors
    ///
    /// Returns [`AuthError::TokenPermissionError`] if the key does not have
    /// admin permissions.
    pub fn require_admin(&self) -> Result<(), AuthError> {
        if self.is_admin {
            Ok(())
        } else {
            Err(AuthError::TokenPermissionError)
        }
    }
}

impl From<Uuid> for ApiKey {
    fn from(key: Uuid) -> Self {
        Self { key }
    }
}

impl FromStr for ApiKey {
    type Err = uuid::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let key = s.parse()?;
        Ok(ApiKey { key })
    }
}

/// Error parsing an API key from a header value.
#[derive(Debug, Error)]
pub enum ApiKeyParseError {
    #[error("header contains invalid format")]
    InvalidFormat,
    #[error("uuid error: {0}")]
    UuidError(#[from] uuid::Error),
}

impl TryFrom<&HeaderValue> for ApiKey {
    type Error = ApiKeyParseError;

    fn try_from(value: &HeaderValue) -> Result<Self, Self::Error> {
        let s = value
            .to_str()
            .ok()
            .and_then(|s| s.trim().strip_prefix("Bearer "))
            .ok_or(ApiKeyParseError::InvalidFormat)?;

        Ok(s.parse()?)
    }
}

/// Requires an API key to access.
///
/// # Errors
///
/// Returns an error if the API key is missing, invalid, or not found in the
/// store.
pub async fn require_auth(
    headers: HeaderMap,
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let perms = get_permissions(&headers, &state.keys)?;

    request.extensions_mut().insert(perms);

    let response = next.run(request).await;
    Ok(response)
}

/// Gets the permissions for a given API key.
///
/// # Errors
///
/// Returns an error if the API key is invalid or not found in the store.
fn get_permissions(headers: &HeaderMap, keys: &ApiKeyStore) -> Result<Permissions, AuthError> {
    let key = get_token(headers)?;
    let perms = keys
        .get(&key)
        .ok_or(AuthError::TokenNotFoundError)?
        .to_owned();
    Ok(perms)
}

/// Extracts the API key from the request headers.
///
/// # Errors
///
/// Returns an error if the API key is missing or invalid.
fn get_token(headers: &HeaderMap) -> Result<ApiKey, AuthError> {
    use AuthError::{MissingTokenError, ParseTokenError};
    let header = headers.get("Authorization").ok_or(MissingTokenError)?;

    ApiKey::try_from(header).map_err(ParseTokenError)
}

/// Represents an authentication error.
#[derive(Debug, Error)]
pub enum AuthError {
    #[error("failed to parse token: {0}")]
    ParseTokenError(#[from] ApiKeyParseError),
    #[error("missing token")]
    MissingTokenError,
    #[error("token not found")]
    TokenNotFoundError,
    #[error("token does not have permission")]
    TokenPermissionError,
}
