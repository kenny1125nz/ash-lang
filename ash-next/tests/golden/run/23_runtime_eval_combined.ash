task check() -> text {
  with echo
  instruct "hello"
} eval(x) {
  x is empty
  x is "other"
} retry 1

flow main() {
  print "{check()}"
}
