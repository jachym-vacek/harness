# harness

Own minimal ai agent written by hand to learn how agentic system works on low level.

## What I'm using

- ollama, openai chat completions api
- `reqwest`, `tokio`, `tokio-util`, `futures-util`, `async-trait` - http, streaming, cancellation
- `serde`, `serde_json`, `schemars` - api json and tool schemas
- `clap`, `toml`, `dirs`, `dotenvy` - cli and config
- `rustyline`, `anstream`, `owo-colors` - terminal
- `anyhow`, `thiserror` - errors

## What I'm not using

- openai responses - abstracts state away, limited support
- ai for writing code - i wouldn't learn anything, ai reviews are acceptable

## Architecture

Agents are using provider - struct with provider trait and tools which is list of tools that implement tool trait

- Provider trait - Implement to add a new provider (eg. OpenAI API, Anthropic API )
- Tools trait - Implement to add a new tool (eg. bash, read, write)
- Agent struct - Represents single agent instance, uses own provider and tools list.
