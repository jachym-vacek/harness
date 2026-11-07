mod openai;

use std::io::{self, prelude::*};

use anyhow::{Ok, Result};
use serde::{Deserialize, Serialize};

use openai::{Message, OpenAI};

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
    client: OpenAI,
}

impl Chat {
    fn new() -> Self {
        Self {
            client: OpenAI::new(),
        }
    }

    async fn send_msg(&mut self, content: &str) -> Result<()> {
        self.client.messages.push(Message {
            role: "user".to_owned(),
            content: Some(content.to_owned()),
            tool_calls: None,
            tool_call_id: None,
        });

        let mut done = false;

        while !done {
            self.client.completion().await?;

            let res_msg = self.client.messages.last().unwrap().clone();

            if let Some(tool_calls) = &res_msg.tool_calls {
                for tool_call in tool_calls {
                    let arguments = serde_json::from_str(&tool_call.function.arguments).unwrap();
                    dbg!(&arguments);
                    let output = add_tool(&arguments);
                    dbg!(&output);
                    self.client.messages.push(Message {
                        role: "tool".to_owned(),
                        content: Some(serde_json::to_string(&output).unwrap()),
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
        println!(
            "ai > {}",
            chat.client
                .messages
                .last()
                .unwrap()
                .content
                .as_ref()
                .unwrap()
        );
    }

    // Ok(())
}
