pub mod openai;

use std::time::Duration;

use async_trait::async_trait;
use thiserror::Error;

use crate::{
    message::{AssistantMessage, Message},
    tools::ToolDefinition,
};

#[async_trait]
pub trait Provider: Send + Sync {
    // `for<'e>` has to be explicit, async_trait rewrites elided lifetimes
    async fn complete(
        &self,
        messages: &[Message],
        tools: &[ToolDefinition],
        on_event: &mut (dyn for<'e> FnMut(StreamEvent<'e>) + Send),
    ) -> Result<Completion, ProviderError>;
}

#[derive(Debug)]
pub enum StreamEvent<'a> {
    Text(&'a str),
    Retrying {
        error: &'a ProviderError,
        delay: Duration,
    },
}

#[derive(Debug)]
pub struct Completion {
    pub message: AssistantMessage,
    /// finish_reason was "length"
    pub truncated: bool,
}

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("could not reach the model API")]
    Request(#[source] reqwest::Error),

    #[error("the model API returned {status}: {message}")]
    Status {
        status: reqwest::StatusCode,
        message: String,
        retry_after: Option<Duration>,
    },

    #[error("the conversation no longer fits in the model's context window: {0}")]
    ContextLength(String),

    #[error("the connection was lost while the model was replying")]
    Stream(#[source] reqwest::Error),

    #[error("the model API reported an error while replying: {0}")]
    Reply(String),

    #[error("the model API sent data that could not be understood")]
    InvalidData(#[source] serde_json::Error),

    #[error("the reply ended before it was complete")]
    Incomplete,

    #[error("the model returned an empty reply")]
    Empty,
}
