# Ash language smoke test.
# Run with: ash tests/smoke.ash
# Tasks target the static `echo` agent, wrapping the `echo` CLI.

type Status = "ok" | "retry" | "stop"

interface Report {
  name: text     # /^[a-z][a-z0-9-]*$/
  count: number
  note?: text
}

input label: text = "ash-smoke"
input status: Status = "ok"
input items: text[] = ["a", "b"]

agent echo {
  cli "echo"
}

task hello-world() -> text {
  purpose "minimal hello world task"
  with echo
  model "demo-model"
  think "low"
  instruct "Hello, world!"
  within 5s
} eval(greeting) {
  greeting is not empty
}

task summarize(repo: text) -> text {
  purpose "summarize a repository"
  with echo
  model "gpt-5-mini"
  think "medium"
  instruct "Summarize {repo}"
  within 5s
}

task default-task() -> text {
  instruct "default echo"
}

code make-report() -> Report {
  run "printf '{{\"name\": \"ok\", \"count\": 1}'"
}

code bad-report() -> Report {
  run "printf '{{\"name\": \"BAD\", \"count\": 1}'"
}

code fail-unit() -> text {
  run "exit 1"
}

code fallback-backup() -> text {
  run "printf fallback-ok"
}

code with-fallback() -> text {
  run "exit 1"
  fallback fallback-backup
} retry 1

code slow() -> text {
  run "sleep 2"
  within 1s
}

flow identity(v: text) -> text {
  return v
} eval(out) {
  out is not empty
}

flow handled-flow() -> text {
  fail "boom"
} on failure f {
  return "flow-handled"
}

flow main() {
  print "smoke={label}"

  hello = hello-world()
  if hello is not "Hello, world!": fail "hello world task"
  print "hello={hello}"

  r = make-report()
  if r.name is not "ok": fail "interface field check"
  if r.count is not 1: fail "number field check"
  print "types=ok"

  a = summarize("ash")
  b = default-task()
  c = do "inline {a}" with echo model "m" think "low" -> text
  if a is not "Summarize ash": fail "task echo"
  if b is not "default echo": fail "default echo"
  if c is not "inline Summarize ash": fail "inline do echo"
  print "agents=ok"

  s = run "printf inline" -> text
  if s is not "inline": fail "inline run"
  print "inline-run=ok"

  if status is "retry":
    fail "wrong branch"
  else if status is "stop":
    fail "wrong branch"
  else:
    print "choice=ok"

  when status {
    "ok": print "when=ok"
    "retry": print "when-retry"
    "stop": print "when-stop"
  }

  for each item in items {
    if item is "b": next
    print "item={item}"
  }

  out = for each item in items: identity(item)
  if not (out is ["a", "b"]): fail "collecting loop"
  print "loops=ok"

  up to 3 times {
    print "loop-once"
    done
  } otherwise: fail "done should skip otherwise"

  up to 2 times {
    print "loop-exhaust"
  } otherwise: print "otherwise=ok"

  x = fail-unit() on failure f {
    if f.kind is not "failed": fail "wrong failure kind"
    recover with "recovered"
  }
  if x is not "recovered": fail "recover with"

  y = with-fallback()
  if y is not "fallback-ok": fail "fallback"

  z = handled-flow()
  if z is not "flow-handled": fail "flow handler"
  print "failures=ok"

  bad = bad-report() on failure f {
    if f.kind is not "invalid": fail "expected invalid"
    recover with { name: "fixed", count: 0 }
  }
  if bad.name is not "fixed": fail "invalid-result recovery"
  print "validation=ok"

  t = slow() on failure f {
    if f.kind is not "timeout": fail "timeout kind"
    recover with "timeout-ok"
  }
  if t is not "timeout-ok": fail "timeout recovery"
  print "timeout=ok"

  print "smoke=all-passed"
}
