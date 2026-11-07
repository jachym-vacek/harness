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
    pub model: String,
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
    pub fn new() -> Self {
        Self {
            url: "http://localhost:11434/v1/chat/completions".to_owned(),
            model: "hf.co/LiquidAI/LFM3-1.7B-GGUF:LFM3-1.7B-Q4_K_M.gguf".to_owned(),
            api_key: None,
            client: reqwest::Client::builder()
                .connection_verbose(true)
                .build()
                .unwrap(),
        }
    }

    // generates one new message
    pub async fn completion(
        &mut self,
        messages: &Vec<MessageParam>,
        tools: &Value,
    ) -> Result<AssistantMessageParam> {
        let payload = json!({
            "model": self.model,
            "messages": messages,
            "reasoning_effort": "none",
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
