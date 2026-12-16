interface Gate {
  ok: bool
}

flow main(g: Gate) -> Gate {
  return g
} eval {
  do "Is it ok?" -> bool
}
