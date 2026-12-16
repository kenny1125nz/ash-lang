code hello() -> text {
  run "printf hello"
}

flow main() {
  s = hello()
  print "{s}"
}
