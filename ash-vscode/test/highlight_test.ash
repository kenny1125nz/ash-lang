# Ash language grammar sample

use "units/review.ash"

input repos: text[]

type Verdict = approve | revise | reject

interface Plan {
  module: text      # /^[a-z][a-z0-9-]*$/
  config: file      # /\.json$/
  notes?: text
}

agent opencode {
  cli "opencode"
  args ["run"]
  model "gpt-5"
  think "high"
}

task review(repo: text, plan: Plan) -> Verdict {
  purpose "review the onboarding change"
  with opencode
  model "gpt-5-mini"
  think "medium"
  instruct @prompts/review.md
  retry 2 with feedback
  within 15m
}

code preflight(repo: text) -> bool {
  run "python checks/preflight.py {repo}"
}

flow main(repo: text) -> Verdict {
  eval {
    result is not empty
  }
  if repo is empty: fail "empty repo"
  g = preflight(repo) on failure f {
    print "failed: {f.reason}"
    recover with false
  }
  when g {
    true: return approve
    false: return reject
  }
}

for each repo in repos {
  review(repo, { module: "app", config: "app.json" }) on failure f {
    print "skipped: {f.reason}"
    next
  }
}
