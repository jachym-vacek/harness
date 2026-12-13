mod stream;
mod wire;

use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use reqwest::{Response, StatusCode, header::RETRY_AFTER};
use serde_json::Value;

use super::{Completion, Provider, ProviderError, StreamEvent};
use crate::{message::Message, tools::ToolDefinition};
use stream::{LineBuffer, ReplyBuilder};
use wire::ChatRequest;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
// ollama sends nothing while it loads the model
const READ_TIMEOUT: Duration = Duration::from_secs(600);

const MAX_RETRIES: u32 = 3;
const FIRST_RETRY_DELAY: Duration = Duration::from_secs(1);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(60);

pub struct OpenAi {
    client: reqwest::Client,
    url: String,
    api_key: Option<String>,
    model: String,
    reasoning_effort: Option<String>,
}

impl OpenAi {
    pub fn new(
        base_url: &str,
        api_key: Option<String>,
        model: String,
        reasoning_effort: Option<String>,
    ) -> Result<Self, reqwest::Error> {
        let client = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .build()?;

        Ok(Self {
            client,
            url: format!("{}/chat/completions", base_url.trim_end_matches('/')),
            api_key,
            model,
            reasoning_effort,
        })
    }

    /// Only covers failures before streaming starts. Retrying later would print
    /// the text twice.
    async fn send(
        &self,
        request: &ChatRequest<'_>,
        on_event: &mut (dyn FnMut(StreamEvent<'_>) + Send),
    ) -> Result<Response, ProviderError> {
        let mut attempt = 0;

        loop {
            let error = match self.send_once(request).await {
                Ok(response) => return Ok(response),
                Err(error) => error,
            };

            if attempt == MAX_RETRIES || !is_temporary(&error) {
                return Err(error);
            }

            let delay = retry_delay(&error, attempt);
            on_event(StreamEvent::Retrying {
                error: &error,
                delay,
            });
            tokio::time::sleep(delay).await;
            attempt += 1;
        }
    }

    async fn send_once(&self, request: &ChatRequest<'_>) -> Result<Response, ProviderError> {
        let mut builder = self.client.post(&self.url).json(request);
        if let Some(api_key) = &self.api_key {
            builder = builder.bearer_auth(api_key);
        }

        let response = builder.send().await.map_err(ProviderError::Request)?;
        if response.status().is_success() {
            Ok(response)
        } else {
            Err(status_error(response).await)
        }
    }
}

#[async_trait]
impl Provider for OpenAi {
    async fn complete(
        &self,
        messages: &[Message],
        tools: &[ToolDefinition],
        on_event: &mut (dyn for<'e> FnMut(StreamEvent<'e>) + Send),
    ) -> Result<Completion, ProviderError> {
        let request = ChatRequest::new(
            &self.model,
            self.reasoning_effort.as_deref(),
            messages,
            tools,
        );

        let mut body = self.send(&request, on_event).await?.bytes_stream();
        let mut lines = LineBuffer::default();
        let mut reply = ReplyBuilder::default();

        while let Some(bytes) = body.next().await {
            lines.push(&bytes.map_err(ProviderError::Stream)?);

            while let Some(line) = lines.next_line() {
                if let Some(text) = reply.push_line(&line)? {
                    on_event(StreamEvent::Text(&text));
                }
            }
        }

        reply.finish()
    }
}

async fn status_error(response: Response) -> ProviderError {
    let status = response.status();
    let retry_after = response
        .headers()
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
        .map(Duration::from_secs);

    let body = response.text().await.unwrap_or_default();
    let message = match serde_json::from_str::<Value>(&body) {
        Ok(json) => wire::error_message(json.get("error").unwrap_or(&json)),
        Err(_) => body,
    };

    if status.is_client_error() && is_context_length_error(&message) {
        return ProviderError::ContextLength(message);
    }
    ProviderError::Status {
        status,
        message,
        retry_after,
    }
}

// error codes differ between servers, so match on the message
fn is_context_length_error(message: &str) -> bool {
    let message = message.to_lowercase();
    ["context length", "context window", "context size"]
        .iter()
        .any(|phrase| message.contains(phrase))
}

fn is_temporary(error: &ProviderError) -> bool {
    match error {
        ProviderError::Request(error) => !error.is_builder(),
        ProviderError::Status { status, .. } => {
            status.is_server_error()
                || matches!(
                    *status,
                    StatusCode::REQUEST_TIMEOUT | StatusCode::TOO_MANY_REQUESTS
                )
        }
        _ => false,
    }
}

fn retry_delay(error: &ProviderError, attempt: u32) -> Duration {
    let requested = match error {
        ProviderError::Status { retry_after, .. } => *retry_after,
        _ => None,
    };
    requested
        .unwrap_or(FIRST_RETRY_DELAY * 2u32.pow(attempt))
        .min(MAX_RETRY_DELAY)
}
