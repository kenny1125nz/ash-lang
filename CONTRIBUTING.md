# Contributing to Ash

## Setup

Build and test the `ash-next` language implementation:

```bash
git clone https://github.com/kenny1125nz/ash-lang.git
cd ash-lang/ash-next
cargo build
cargo test
```

Requirements: Rust stable (edition 2021).

## Project Structure

```
ash-next/
├── Cargo.toml
├── src/
│   ├── main.rs        # CLI: parse, check, run, graph
│   ├── lib.rs         # Library entry points
│   ├── lexer.rs       # Tokenizer
│   ├── parser.rs      # Parser and AST construction
│   ├── ast.rs         # AST types
│   ├── checker.rs     # Types, names, contracts, static checks
│   ├── eval.rs        # Interpreter, contracts, failures, resume
│   ├── graph.rs       # Static flow graph (JSON and DOT)
│   ├── diag.rs        # Diagnostics and error codes
│   └── telemetry/     # Events, JSONL sinks and telemetry transport
└── tests/
    └── golden/        # Conformance fixtures: check, parse, run, events, graph, resume
```

The language specification draft lives at `docs/blog/2026-12-04-ash-language-draft-specification-v0.md`.
Golden fixtures define the target behaviour; each `.ash` file is paired with a `.json` expectation.

## Development

```bash
cd ash-next
cargo build
cargo test
cargo run -- check path/to/file.ash
cargo run -- run path/to/file.ash
```

Documentation is assembled from `docs/units/*.md` and `docs/targets/*.json`:

```bash
node docs/assemble.js
```

## Pull Requests

- Ensure `cargo build` and `cargo test` pass locally
- Add or update golden fixtures for language and runtime changes
- Follow existing code style and conventions
- Keep PRs focused and describe the motivation

## License

By contributing, you agree that your contributions will be licensed under the AGPLv3 License.
