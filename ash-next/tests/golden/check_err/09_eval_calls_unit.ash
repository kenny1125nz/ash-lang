interface Gate {
  ok: bool
}

code is-ok() -> bool {
  run "true"
}

flow main(g: Gate) -> bool {
  return g.ok
} eval {
  is-ok()
}
