---
{"id": "quick-start", "title": "Quick Start"}
---

## Quick Start

Create a file named `hello.ash`:

```ash
input name: text = "world"

flow main() {
  print "hello {name}"
}
```

Run it:

```bash
ash hello.ash
```

Pass inputs from JSON:

```bash
ash run hello.ash --input '{"name": "Ash"}'
# or from a file
ash run hello.ash --input @inputs.json
```

Validate without running, and inspect the graph:

```bash
ash check hello.ash
ash graph hello.ash
ash graph hello.ash dot
```

### Call an agent

Declare an agent CLI and a task, then call it from a flow:

```ash
agent opencode {
  cli "opencode"
  args ["run"]
}

task review(repo: text) -> text {
  purpose "review the repository"
  with opencode
  instruct "Review {repo} and report findings"
  within 10m
} retry 2

flow main(repo: text) {
  print "{review(repo)}"
}
```

When `with` is omitted, the built-in `echo` agent is used — useful for tests and dry runs.
