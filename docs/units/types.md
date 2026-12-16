---
{"id": "types", "title": "Types"}
---

## Types

Every value has a type. A script is type-checked before it runs, and values that cross a unit boundary are validated at run time against the declared type and field rules.

### Built-in types

| Type | Values |
| --- | --- |
| `text` | UTF-8 text |
| `number` | Numeric value |
| `bool` | `true` or `false` |
| `file` | Path to an existing file, checked at the boundary |
| `dir` | Path to an existing directory, checked at the boundary |
| `nothing` | No value; the result of a unit that returns nothing (may be omitted) |
| `T[]` | Ordered list of `T` |
| `{ name: T; other?: T }` | Object type literal |
| `"a" \| "b" \| "c"` | Union of string literals (a closed set) |
| `Name` | A named type declared with `type` or `interface` |

### Named types and records

```ash
type Tier = "architectural" | "component" | "leaf"

interface Plan {
  module: text          # /^[a-z][a-z0-9-]*$/
  tier: Tier
  config: file          # /\.json$/
  notes?: text
}
```

- Interfaces declare record types. Fields are required unless marked `?`.
- `type` declares an alias, a closed set (union of quoted string literals), or a union of named types.
- An optional field reads as `nothing` when absent. It can be interpolated or tested with `is empty` / `is not empty`. Using it where a `T` is required is a static error unless it has been narrowed in a branch.
- Records are structural. Fields not declared in the type are not visible to the flow.

### Field validation rules

A trailing `# /regex/` comment on a field declaration is a validation rule:

```ash
interface Artifact {
  name: text    # /^[a-z0-9-]+$/
  path: file    # /\.json$/
  out: dir      # /^build\//
}
```

- Allowed only on fields of type `text`, `file` or `dir`; using one on another type is a static error.
- Each regex is compiled at load time; invalid patterns are static errors.
- The regex matches as written. Anchor with `^` and `$` to require a whole-value match.
- A present field that does not match is an `invalid` contract violation naming the field path. Absent optional fields skip their rule.

### Producing types from samples

```ash
type Finding = like @samples/finding.json
```

`like @sample.json` infers a type from a JSON example: objects become records with all fields required, arrays become `T[]`, strings become `text`, numbers become `number`, booleans become `bool`. `null`, empty arrays and mixed arrays cannot be inferred and must be written explicitly. Inferred types carry no validation rules until you write them out.

### Closed sets

A union of quoted string literals is a closed set:

```ash
type Verdict = "approve" | "revise" | "reject"

flow main(v: Verdict) {
  when v {
    "approve": print "approved"
    "revise": print "rework"
    "reject": print "rejected"
  }
}
```

A value of a closed-set type is valid only if it is one of its members. `when` must cover every member, or have an `else`; the checker enforces this.
