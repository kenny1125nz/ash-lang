interface Gate {
  ok: bool
  reason?: text
}

flow main(g: Gate) -> text {
  return g.reason
}
