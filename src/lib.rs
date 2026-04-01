/// The admin interface.
pub mod admin;

/// Errors for the application.
pub mod error;

/// LLM utilities for communicating with the upstream server.
pub mod llm;

/// The proxy interface.
pub mod proxy;

/// The internal state of the application.
pub mod state;

/// Authentication for the application.
pub mod auth;

/// Strategies for choosing an entry from a collection.
pub mod strategy;

/// JSON utilities.
pub mod json;
