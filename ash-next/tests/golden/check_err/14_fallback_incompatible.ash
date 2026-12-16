task primary() -> text {
  with echo
  instruct "p"
  fallback backup
}

task backup() -> bool {
  with echo
  instruct "b"
}

flow main() -> text {
  return primary()
}
