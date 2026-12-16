task make() -> text {
  with echo
  instruct "hello"
} eval(x) {
  x is not empty
}

flow main() -> text {
  return make()
} eval(out) {
  out is "hello"
}
