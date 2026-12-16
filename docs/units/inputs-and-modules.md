---
{"id": "inputs-and-modules", "title": "Inputs and Modules"}
---

## Inputs and Modules

### Inputs

`input` declares a parameter of the main flow, with an optional default:

```ash
input repos: text[]
input app: text = "bispricingapp"
```

Values come from the command line as JSON or from a JSON file and are validated against their declared types before the run starts:

```bash
ash run script.ash --input '{"repos": ["api", "web"]}'
ash run script.ash --input @inputs.json
```

When an input is omitted, its default is used. Unknown or missing values are reported as an `invalid` failure before execution begins.

### Modules

`use` imports the declarations of another file (types, agents, units and flows):

```ash
use "units/bitbucket.ash"
use "npm-install.ash"

flow main() {
  npm-install("my-app")
}
```

- Paths are relative to the declaring file.
- The imported file's main flow is callable as a flow named after the file stem (`npm-install.ash` becomes `npm-install`), with its `input` declarations as parameters.
- Name clashes between imported and local declarations are static errors.
- Duplicate declarations in the same file are also errors.

Example `greet.ash`:

```ash
flow main(who: text) {
  print "hello {who}"
}
```

Another file can import and call it:

```ash
use "greet.ash"

flow main() {
  greet("Ash")
}
```
