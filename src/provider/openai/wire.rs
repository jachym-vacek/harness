use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{message::Message, tools::ToolDefinition};

#[derive(Debug, Serialize)]
pub struct ChatRequest<'a> {
    model: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<&'a str>,
    messages: Vec<RequestMessage<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<RequestTool<'a>>,
    stream: bool,
}

impl<'a> ChatRequest<'a> {
    pub fn new(
        model: &'a str,
        reasoning_effort: Option<&'a str>,
        messages: &'a [Message],
        tools: &'a [ToolDefinition],
    ) -> Self {
        Self {
            model,
            reasoning_effort,
            messages: messages.iter().map(RequestMessage::from).collect(),
            tools: tools
                .iter()
                .map(|function| RequestTool::Function { function })
                .collect(),
            stream: true,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "role", rename_all = "lowercase")]
enum RequestMessage<'a> {
    System {
        content: &'a str,
    },
    User {
        content: &'a str,
    },
    Assistant {
        content: Option<&'a str>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        tool_calls: Vec<RequestToolCall<'a>>,
    },
    Tool {
        tool_call_id: &'a str,
        content: &'a str,
    },
}

impl<'a> From<&'a Message> for RequestMessage<'a> {
    fn from(message: &'a Message) -> Self {
        match message {
            Message::System(content) => Self::System { content },
            Message::User(content) => Self::User { content },
            Message::Assistant(message) => Self::Assistant {
                content: message.text.as_deref(),
                tool_calls: message
                    .tool_calls
                    .iter()
                    .map(|call| RequestToolCall::Function {
                        id: &call.id,
                        function: RequestFunctionCall {
                            name: &call.name,
                            arguments: &call.arguments,
                        },
                    })
                    .collect(),
            },
            Message::Tool { call_id, content } => Self::Tool {
                tool_call_id: call_id,
                content,
            },
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum RequestToolCall<'a> {
    Function {
        id: &'a str,
        function: RequestFunctionCall<'a>,
    },
}

#[derive(Debug, Serialize)]
struct RequestFunctionCall<'a> {
    name: &'a str,
    arguments: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum RequestTool<'a> {
    Function { function: &'a ToolDefinition },
}

#[derive(Debug, Deserialize)]
pub struct Chunk {
    #[serde(default)]
    pub choices: Vec<ChunkChoice>,
    pub error: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct ChunkChoice {
    #[serde(default)]
    pub delta: Delta,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Delta {
    pub content: Option<String>,
    pub tool_calls: Option<Vec<ToolCallDelta>>,
}

#[derive(Debug, Deserialize)]
pub struct ToolCallDelta {
    #[serde(default)]
    pub index: usize,
    pub id: Option<String>,
    pub function: Option<FunctionDelta>,
}

#[derive(Debug, Deserialize)]
pub struct FunctionDelta {
    pub name: Option<String>,
    pub arguments: Option<String>,
}

/// Either `{"message": "..."}` or a plain string, depending on the server.
pub fn error_message(error: &Value) -> String {
    error
        .get("message")
        .unwrap_or(error)
        .as_str()
        .map_or_else(|| error.to_string(), str::to_owned)
}
