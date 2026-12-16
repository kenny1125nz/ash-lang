interface Gate {
  ok: bool
}

flow main(g: Gate) {
  print "{g.missing}"
}
