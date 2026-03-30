use std::{collections::HashMap, str::FromStr, sync::Arc};

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use axum_extra::{
    TypedHeader,
    headers::{Authorization, authorization::Bearer},
};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::error::AppError;

#[derive(Clone)]
pub struct ApiKeyStore(Arc<ApiKeyStoreInner>);

/// Stores API keys and their associated permissions.
pub struct ApiKeyStoreInner {
    keys: HashMap<ApiKey, Permissions>,
}

impl FromIterator<AccessKeyConfig> for ApiKeyStore {
    fn from_iter<T: IntoIterator<Item = AccessKeyConfig>>(iter: T) -> Self {
        let inner = ApiKeyStoreInner {
            keys: iter
                .into_iter()
                .map(|AccessKeyConfig { key, permissions }| (key, permissions))
                .collect(),
        };

        Self(Arc::new(inner))
    }
}

impl ApiKeyStore {
    /// Gets the permissions for a given API key, if it exists.
    pub fn get(&self, key: &ApiKey) -> Option<&Permissions> {
        self.0.keys.get(key)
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
    #[error("uuid error: {0}")]
    UuidError(#[from] uuid::Error),
}

impl TryFrom<Authorization<Bearer>> for ApiKey {
    type Error = ApiKeyParseError;

    fn try_from(value: Authorization<Bearer>) -> Result<Self, Self::Error> {
        Ok(value.token().parse()?)
    }
}

/// Requires an API key to access.
///
/// # Errors
///
/// Returns an error if the API key is missing, invalid, or not found in the
/// store.
pub async fn require_auth(
    TypedHeader(auth): TypedHeader<Authorization<Bearer>>,
    State(state): State<ApiKeyStore>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let token = ApiKey::try_from(auth).map_err(AuthError::ParseTokenError)?;

    let perms = state
        .get(&token)
        .ok_or(AuthError::TokenNotFoundError)?
        .to_owned();

    request.extensions_mut().insert(perms);

    let response = next.run(request).await;
    Ok(response)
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
