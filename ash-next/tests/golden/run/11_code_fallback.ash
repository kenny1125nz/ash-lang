code primary() -> text {
  run "exit 1"
  fallback backup
}

code backup() -> text {
  run "printf backup"
}

flow main() {
  x = primary()
  print "{x}"
}
