use anyhow::Result;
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
    pub messages: Vec<Message>,
    pub tools: Value,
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
            messages: vec![Message {
                role: "system".to_owned(),
                content: Some("You are a helpful AI agent.".to_owned()),
                tool_calls: None,
                tool_call_id: None,
            }],
            tools: json!([
                {
                    "type": "function",
                    "function": {
                        "name": "add_numbers",
                        "description": "Add two numbers together",
                        "parameters": {
                            "type": "object",
                            "properties": {
                                "a": {
                                    "type": "number",
                                    "description": "Number A",
                                },
                                "b": {
                                    "type": "number",
                                    "description": "Number B",
                                },
                            },
                            "required": ["a", "b"],
                        }
                    }
                }
            ]),
        }
    }

    // generates one new message
    pub async fn completion(&mut self) -> Result<()> {
        let payload = json!({
            "model": self.model,
            "messages": &self.messages,
            "reasoning_effort": "none",
            "tools": &self.tools
        });

        let mut post = self.client.post(&self.url).json(&payload);

        if let Some(api_key) = &self.api_key {
            post = post.bearer_auth(api_key);
        }

        let res: ChatCompletion = post.send().await?.json().await?;

        let res_msg = &res.choices[0].message;

        self.messages.push(res_msg.clone());

        Ok(())
    }
}
