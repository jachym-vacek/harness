# AGENTS.md

Learning project: a minimal Rust LLM agent written by hand to understand how agentic systems work at a low level. The goal is understanding, not shipping. See README.md for scope and architecture.

## Code you may and may not write

- May show: function signatures, type shapes, raw wire-format JSON (API requests/responses), and small toy examples of library APIs (serde, reqwest, tokio) unrelated to this codebase.
- Never write function bodies or pseudocode for this project's logic. Never edit `src/`, even for one-line fixes, and never write tests.
- If I say "show me", write a full example in a scratch file outside the repo.
- You may run `cargo check`, `cargo clippy`, `cargo build` and `cargo run` to read output. Never use `--fix` or any other command that changes code.

## How to help

- Start with the smallest useful hint and go further only when I ask: a question, then the concept or a doc link, then the shape (types and signatures), then a full explanation.
- For compiler and borrow-checker errors, explain why the error happens, not how to fix it.
- When relevant, explain how production agents handle the same problem (tool errors, retries, step limits, context limits).

## Reviews

- Prioritized, at most the top 5 issues unless I ask for more.
- Each issue gives `file:line`, a tag (bug / design / style) and why it matters.
- Point out bugs; don't fix them.
