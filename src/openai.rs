use anyhow::{Ok, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ToolCallFunction {
    pub arguments: String,
    pub name: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ToolCall {
    pub id: String,
    pub function: ToolCallFunction,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Message {
    pub role: String,
    pub content: Option<String>,
    pub tool_calls: Option<Vec<ToolCall>>,
    pub tool_call_id: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Choice {
    pub finish_reason: String,
    pub message: Message,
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
    pub async fn completion(&mut self, messages: &Vec<Message>, tools: &Value) -> Result<Message> {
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

        Ok(res.choices[0].message.clone())
    }
}
