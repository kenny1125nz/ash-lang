interface Plan {
  module: text
}

agent opencode {
  cli "opencode"
  args ["run"]
  model "gpt-5"
  think "high"
}

task plan(repo: text) -> Plan {
  purpose "plan the repo"
  with opencode
  model "gpt-5-mini"
  think "medium"
  instruct "Plan {repo}"
  within 15m
} retry 2 with @../modules/retry.md

flow main(repo: text) -> Plan {
  return plan(repo)
}
