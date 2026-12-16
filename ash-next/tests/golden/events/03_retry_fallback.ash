code primary() -> text {
  run "exit 1"
  fallback backup
} retry 1

code backup() -> text {
  run "printf backup"
}

flow main() {
  print "{primary()}"
}
