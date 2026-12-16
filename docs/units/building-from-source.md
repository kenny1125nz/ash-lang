---
{"id": "building-from-source", "title": "Building from Source"}
---

## Building from Source

Build the `ash-next` crate:

```bash
git clone https://github.com/kenny1125nz/ash-lang.git
cd ash-lang/ash-next
cargo build --release
```

Run the test suite, including the golden conformance fixtures:

```bash
cargo test
```

Requirements: Rust stable (edition 2021).
