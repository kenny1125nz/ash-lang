interface Gate {
  ok: bool
  reason?: text
}

code preflight(repo: text) -> Gate {
  run "check {repo}"
}

flow main(repo: text) -> text {
  g = preflight(repo) on failure f {
    recover with { ok: false, reason: "failed: " }
  }
  if g.reason is empty {
    return "unknown"
  } else {
    return g.reason
  }
}
