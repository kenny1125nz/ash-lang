task a() {
  with echo
  instruct "a"
  fallback b
}

task b() {
  with echo
  instruct "b"
  fallback a
}

flow main() {
  a()
}
