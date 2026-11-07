use anyhow::{Ok, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct MessageFunctionToolCall {
    pub arguments: String,
    pub name: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct MessageToolCall {
    pub id: String,
    pub function: MessageFunctionToolCall,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SystemMessageParam {
    pub content: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct UserMessageParam {
    pub content: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct AssistantMessageParam {
    pub content: Option<String>,
    pub tool_calls: Option<Vec<MessageToolCall>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ToolMessageParam {
    pub content: String,
    pub tool_call_id: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(tag = "role", rename_all = "lowercase")]
pub enum MessageParam {
    System(SystemMessageParam),
    User(UserMessageParam),
    Assistant(AssistantMessageParam),
    Tool(ToolMessageParam),
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Choice {
    pub finish_reason: String,
    pub message: MessageParam,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ChatCompletion {
    pub choices: Vec<Choice>,
}

pub struct OpenAI {
    pub url: String,
    pub api_key: Option<String>,
    pub client: reqwest::Client,
}

impl From<SystemMessageParam> for MessageParam {
    fn from(value: SystemMessageParam) -> Self {
        MessageParam::System(value)
    }
}

impl From<UserMessageParam> for MessageParam {
    fn from(value: UserMessageParam) -> Self {
        MessageParam::User(value)
    }
}

impl From<AssistantMessageParam> for MessageParam {
    fn from(value: AssistantMessageParam) -> Self {
        MessageParam::Assistant(value)
    }
}

impl From<ToolMessageParam> for MessageParam {
    fn from(value: ToolMessageParam) -> Self {
        MessageParam::Tool(value)
    }
}

impl OpenAI {
    pub fn new(url: &str, api_key: Option<String>) -> Self {
        Self {
            url: url.to_owned(),
            api_key: api_key,
            client: reqwest::Client::builder()
                .connection_verbose(true)
                .build()
                .unwrap(),
        }
    }

    // generates one new message
    pub async fn completion(
        &mut self,
        model: &str,
        messages: &Vec<MessageParam>,
        // TODO: Turn into enum
        reasoning_effort: &str,
        tools: &Value,
    ) -> Result<AssistantMessageParam> {
        // TODO: Turn into struct
        let payload = json!({
            "model": model,
            "messages": messages,
            "reasoning_effort": reasoning_effort,
            "tools": tools
        });

        let mut post = self.client.post(&self.url).json(&payload);

        if let Some(api_key) = &self.api_key {
            post = post.bearer_auth(api_key);
        }

        let res: ChatCompletion = post.send().await?.json().await?;

        if let MessageParam::Assistant(assistant) = &res.choices[0].message {
            return Ok(assistant.clone());
        } else {
            panic!();
        }
    }
}
