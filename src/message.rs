#[derive(Debug, Clone)]
pub enum Message {
    System(String),
    User(String),
    Assistant(AssistantMessage),
    Tool { call_id: String, content: String },
}

#[derive(Debug, Clone)]
pub struct AssistantMessage {
    pub text: Option<String>,
    pub tool_calls: Vec<ToolCall>,
}

#[derive(Debug, Clone)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// Raw JSON from the model, can be invalid
    pub arguments: String,
}
