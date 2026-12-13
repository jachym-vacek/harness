use std::num::NonZeroU32;

use thiserror::Error;
use tokio_util::sync::CancellationToken;

use crate::{
    message::{Message, ToolCall},
    provider::{Provider, ProviderError, StreamEvent},
    tools::{ToolError, ToolRegistry},
};

#[derive(Debug)]
pub enum AgentEvent<'a> {
    Stream(StreamEvent<'a>),
    ToolStarted(&'a ToolCall),
    ToolFailed(&'a ToolError),
    ReplyTruncated,
}

#[derive(Debug, Error)]
pub enum AgentError {
    #[error(transparent)]
    Provider(#[from] ProviderError),

    #[error("stopped after {0} steps without finishing")]
    StepLimit(NonZeroU32),

    #[error("interrupted")]
    Interrupted,
}

pub struct Agent {
    provider: Box<dyn Provider>,
    tools: ToolRegistry,
    max_steps: NonZeroU32,
    /// history[0] is the system prompt
    history: Vec<Message>,
}

impl Agent {
    pub fn new(
        provider: Box<dyn Provider>,
        tools: ToolRegistry,
        system_prompt: String,
        max_steps: NonZeroU32,
    ) -> Self {
        Self {
            provider,
            tools,
            max_steps,
            history: vec![Message::System(system_prompt)],
        }
    }

    pub fn clear(&mut self) {
        self.history.truncate(1);
    }

    /// Loops until the model replies without tool calls.
    pub async fn run(
        &mut self,
        prompt: String,
        cancel: &CancellationToken,
        on_event: &mut (dyn FnMut(AgentEvent<'_>) + Send),
    ) -> Result<(), AgentError> {
        self.history.push(Message::User(prompt));

        for _ in 0..self.max_steps.get() {
            let mut on_stream = |event: StreamEvent<'_>| on_event(AgentEvent::Stream(event));
            let result = tokio::select! {
                result = self.provider.complete(
                    &self.history,
                    self.tools.definitions(),
                    &mut on_stream,
                ) => result,
                () = cancel.cancelled() => return Err(AgentError::Interrupted),
            };
            let completion = match result {
                Ok(completion) => completion,
                Err(error) => {
                    self.discard_unanswered_prompt();
                    return Err(error.into());
                }
            };

            if completion.truncated {
                on_event(AgentEvent::ReplyTruncated);
            }

            let tool_calls = completion.message.tool_calls.clone();
            self.history.push(Message::Assistant(completion.message));
            if tool_calls.is_empty() {
                return Ok(());
            }

            self.run_tools(tool_calls, cancel, on_event).await?;
        }

        Err(AgentError::StepLimit(self.max_steps))
    }

    /// Every call needs a result in the history, even after Ctrl+C, or the API
    /// rejects the next request.
    async fn run_tools(
        &mut self,
        calls: Vec<ToolCall>,
        cancel: &CancellationToken,
        on_event: &mut (dyn FnMut(AgentEvent<'_>) + Send),
    ) -> Result<(), AgentError> {
        for call in calls {
            let content = if cancel.is_cancelled() {
                "Not run: the user interrupted the turn.".to_owned()
            } else {
                on_event(AgentEvent::ToolStarted(&call));
                tokio::select! {
                    result = self.tools.call(&call) => result.unwrap_or_else(|error| {
                        on_event(AgentEvent::ToolFailed(&error));
                        format!("Error: {error}")
                    }),
                    () = cancel.cancelled() => {
                        "Interrupted by the user. It may have partly run.".to_owned()
                    }
                }
            };
            self.history.push(Message::Tool {
                call_id: call.id,
                content,
            });
        }

        if cancel.is_cancelled() {
            Err(AgentError::Interrupted)
        } else {
            Ok(())
        }
    }

    /// Otherwise a prompt over the context limit would fail every later turn too.
    fn discard_unanswered_prompt(&mut self) {
        if matches!(self.history.last(), Some(Message::User(_))) {
            self.history.pop();
        }
    }
}
