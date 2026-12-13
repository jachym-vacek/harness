use super::wire::{self, Chunk, ToolCallDelta};
use crate::{
    message::{AssistantMessage, ToolCall},
    provider::{Completion, ProviderError},
};

/// Buffers bytes, not a String, because a chunk can end in the middle of a
/// UTF-8 character.
#[derive(Debug, Default)]
pub struct LineBuffer {
    bytes: Vec<u8>,
}

impl LineBuffer {
    pub fn push(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    pub fn next_line(&mut self) -> Option<String> {
        let end = self.bytes.iter().position(|&byte| byte == b'\n')?;
        let line: Vec<u8> = self.bytes.drain(..=end).collect();
        Some(String::from_utf8_lossy(&line).trim_end().to_owned())
    }
}

#[derive(Debug, Default)]
pub struct ReplyBuilder {
    text: String,
    tool_calls: Vec<PartialToolCall>,
    finish_reason: Option<String>,
    done: bool,
}

#[derive(Debug)]
struct PartialToolCall {
    index: usize,
    id: String,
    name: String,
    arguments: String,
}

impl ReplyBuilder {
    /// Returns the new text, if the line had any.
    pub fn push_line(&mut self, line: &str) -> Result<Option<String>, ProviderError> {
        let Some(data) = line.strip_prefix("data:").map(str::trim) else {
            return Ok(None);
        };
        if data == "[DONE]" {
            self.done = true;
            return Ok(None);
        }

        let chunk: Chunk = serde_json::from_str(data).map_err(ProviderError::InvalidData)?;
        if let Some(error) = chunk.error {
            return Err(ProviderError::Reply(wire::error_message(&error)));
        }
        // usage chunk has no choices
        let Some(choice) = chunk.choices.into_iter().next() else {
            return Ok(None);
        };

        if choice.finish_reason.is_some() {
            self.finish_reason = choice.finish_reason;
        }
        for delta in choice.delta.tool_calls.unwrap_or_default() {
            self.push_tool_call(delta);
        }

        let text = choice.delta.content.filter(|text| !text.is_empty());
        if let Some(text) = &text {
            self.text.push_str(text);
        }
        Ok(text)
    }

    /// Only the first delta has the id and name, the rest append to arguments.
    fn push_tool_call(&mut self, delta: ToolCallDelta) {
        let id = delta.id.unwrap_or_default();

        // some servers send index 0 for every call, so check the id too
        let existing = self.tool_calls.iter().rposition(|call| {
            call.index == delta.index && (id.is_empty() || call.id.is_empty() || call.id == id)
        });
        let position = existing.unwrap_or_else(|| {
            self.tool_calls.push(PartialToolCall {
                index: delta.index,
                id: String::new(),
                name: String::new(),
                arguments: String::new(),
            });
            self.tool_calls.len() - 1
        });

        let call = &mut self.tool_calls[position];
        if call.id.is_empty() {
            call.id = id;
        }
        if let Some(function) = delta.function {
            if call.name.is_empty() {
                call.name = function.name.unwrap_or_default();
            }
            call.arguments
                .push_str(function.arguments.as_deref().unwrap_or_default());
        }
    }

    pub fn finish(self) -> Result<Completion, ProviderError> {
        if !self.done && self.finish_reason.is_none() {
            return Err(ProviderError::Incomplete);
        }
        if self.text.is_empty() && self.tool_calls.is_empty() {
            return Err(ProviderError::Empty);
        }

        let tool_calls = self
            .tool_calls
            .into_iter()
            .enumerate()
            .map(|(position, call)| ToolCall {
                id: if call.id.is_empty() {
                    format!("call_{position}")
                } else {
                    call.id
                },
                name: call.name,
                arguments: call.arguments,
            })
            .collect();

        Ok(Completion {
            message: AssistantMessage {
                text: Some(self.text).filter(|text| !text.is_empty()),
                tool_calls,
            },
            truncated: self.finish_reason.as_deref() == Some("length"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_split_inside_a_character() {
        let bytes = "data: č\n".as_bytes();
        let mut lines = LineBuffer::default();

        lines.push(&bytes[..7]);
        assert_eq!(lines.next_line(), None);
        lines.push(&bytes[7..]);
        assert_eq!(lines.next_line().as_deref(), Some("data: č"));
    }

    #[test]
    fn parallel_calls_that_all_have_index_0() {
        let mut reply = ReplyBuilder::default();
        for line in [
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"a","function":{"name":"read","arguments":"{}"}}]}}]}"#,
            r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"b","function":{"name":"write","arguments":"{}"}}]}}]}"#,
            "data: [DONE]",
        ] {
            reply.push_line(line).unwrap();
        }

        let calls = reply.finish().unwrap().message.tool_calls;
        let names: Vec<_> = calls.iter().map(|call| call.name.as_str()).collect();
        assert_eq!(names, ["read", "write"]);
    }
}
