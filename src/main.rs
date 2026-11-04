mod openai;

use std::io::{self, prelude::*};

use anyhow::{Ok, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

use openai::*;

#[derive(Debug, Deserialize, Serialize)]
struct AddInSchema {
    a: i32,
    b: i32,
}

#[derive(Debug, Deserialize, Serialize)]
struct AddOutSchema {
    output: i32,
}

fn add_tool(AddInSchema { a, b }: &AddInSchema) -> AddOutSchema {
    AddOutSchema { output: a + b }
}

struct Chat {
    url: String,
    model: String,
    client: reqwest::Client,
    messages: Vec<Message>,
}

impl Chat {
    fn new() -> Self {
        Self {
            url: "http://localhost:11434/v1/chat/completions".to_owned(),
            model: "hf.co/LiquidAI/LFM3-1.7B-GGUF:LFM3-1.7B-Q4_K_M.gguf".to_owned(),
            client: Client::new(),
            messages: vec![Message {
                role: "system".to_owned(),
                content: "You are a helpful AI agent.".to_owned(),
                tool_calls: None,
                tool_call_id: None,
            }],
        }
    }

    /// one step, get completion from llm when needed
    async fn completion(&mut self) -> Result<()> {
        let tools = json!([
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
                    },
                }
            }
        ]);

        let payload = json!({
            "model": self.model,
            "messages": &self.messages,
            "reasoning_effort": "none",
            "tools": tools
        });

        let res: ChatCompletion = self
            .client
            .post(&self.url)
            .json(&payload)
            .send()
            .await?
            .json()
            .await?;

        let res_msg = &res.choices[0].message;

        self.messages.push(res_msg.clone());

        Ok(())
    }

    async fn send_msg(&mut self, content: &str) -> Result<()> {
        self.messages.push(Message {
            role: "user".to_owned(),
            content: content.to_owned(),
            tool_calls: None,
            tool_call_id: None,
        });

        let mut done = false;

        while !done {
            self.completion().await?;

            let res_msg = self.messages.last().unwrap().clone();

            if let Some(tool_calls) = &res_msg.tool_calls {
                for tool_call in tool_calls {
                    dbg!(tool_call);
                    let arguments = serde_json::from_str(&tool_call.function.arguments).unwrap();
                    dbg!(&arguments);
                    let output = add_tool(&arguments);
                    dbg!(&output);
                    self.messages.push(Message {
                        role: "tool".to_owned(),
                        content: serde_json::to_string(&output).unwrap(),
                        tool_calls: None,
                        tool_call_id: Some(tool_call.id.clone()),
                    });
                }
            } else {
                done = true;
            }
        }

        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenv::dotenv().ok();

    let mut chat = Chat::new();
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    loop {
        print!("user > ");
        stdout.flush()?;
        let mut buf = String::new();
        stdin.read_line(&mut buf)?;
        if buf.trim().is_empty() {
            continue;
        }
        chat.send_msg(&buf).await?;
        println!("ai > {}", chat.messages.last().unwrap().content);
        dbg!(&chat.messages);
    }

    // Ok(())
}
