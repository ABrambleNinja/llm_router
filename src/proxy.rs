use std::{convert::Infallible, fmt::Display};

use axum::{
    Json, Router,
    extract::State,
    response::{IntoResponse, sse::Event},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    error::AppError,
    json::UnstructuredData,
    llm,
    state::{
        AppState,
        client::ForwardedResponse,
        provider::{ProviderManager, RequestModelName},
    },
};

#[expect(
    clippy::doc_markdown,
    reason = "`OpenAI` is not the name of a struct that needs to be linked"
)]
/// The router that implements (a subset of) the OpenAI spec.
pub fn router(app_state: AppState) -> Router {
    Router::new()
        .route("/models", get(get_models))
        .route("/chat/completions", post(handle_chat_completions))
        .with_state(app_state)
}

/// Gets all models for all providers.
async fn get_models(State(providers): State<ProviderManager>) -> Json<llm::response::ModelList> {
    Json(providers.read().await.get_models())
}

/// Rather than running inference, this returns the entire input as a response.
fn handle_chat_completions_log(
    payload: &RawChatCompletion,
) -> Result<CompletionResponder, AppError> {
    let pretty_request = serde_json::to_string_pretty(&payload.data)?;

    println!("received echo request:\n{pretty_request}");

    let stream = payload
        .data
        .0
        .get("stream")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);

    let content = CompletionResponseMessage::new(pretty_request, stream);

    if stream {
        Ok(CompletionResponder::Streaming(content))
    } else {
        Ok(CompletionResponder::AllAtOnce(content))
    }
}

/// Forwards a chat completion request to the relevant upstream provider.
async fn handle_chat_completions(
    State(app_state): State<AppState>,
    Json(payload): Json<RawChatCompletion>,
) -> Result<CompletionResponder, AppError> {
    if let RequestModelName::CustomModel(model_name) = &payload.model
        && model_name.to_string() == "echo"
    {
        return handle_chat_completions_log(&payload);
    }

    Ok(CompletionResponder::Forwarded(
        app_state.handle_chat_completion(payload).await?,
    ))
}

/// The payload for a chat completion request.
/// Expects the model name to be a [`RequestModelName`].
#[derive(Deserialize)]
pub struct RawChatCompletion {
    pub model: RequestModelName,

    #[serde(flatten)]
    pub data: UnstructuredData,
}

enum CompletionResponder {
    AllAtOnce(CompletionResponseMessage),
    Streaming(CompletionResponseMessage),
    Forwarded(ForwardedResponse),
}

impl IntoResponse for CompletionResponder {
    fn into_response(self) -> axum::response::Response {
        match self {
            CompletionResponder::AllAtOnce(message) => axum::Json(message).into_response(),
            CompletionResponder::Streaming(message) => {
                let message = serde_json::to_string(&message).unwrap();
                let event = Event::default().data(message);
                let future = futures::future::ready(Ok::<_, Infallible>(event));
                let stream = futures::stream::once(future);
                axum::response::Sse::new(stream).into_response()
            }
            CompletionResponder::Forwarded(response) => response.into_response(),
        }
    }
}

impl CompletionResponseMessage {
    fn new(content: String, stream: bool) -> Self {
        let id = Uuid::new_v4();
        let message = Message {
            role: Role::Assistant,
            content,
        };
        let choice = if stream {
            Choice::Delta(message)
        } else {
            Choice::Message(message)
        };
        let choices = vec![choice];
        Self { id, choices }
    }
}

#[derive(Serialize)]
struct CompletionResponseMessage {
    id: Uuid,
    choices: Vec<Choice>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Choice {
    Message(Message),
    Delta(Message),
}

#[derive(Serialize, Deserialize)]
struct Message {
    role: Role,
    content: String,
}

#[derive(Serialize, Deserialize)]
#[allow(unused)]
#[serde(rename_all = "snake_case")]
enum Role {
    System,
    User,
    Assistant,
}

impl Display for Role {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Role::System => write!(f, "system"),
            Role::User => write!(f, "user"),
            Role::Assistant => write!(f, "assistant"),
        }
    }
}
