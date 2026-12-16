task make() -> text {
  with echo
  instruct "hello"
} eval(r) {
  r is empty
}

flow main() {
  print "{make()}"
}
