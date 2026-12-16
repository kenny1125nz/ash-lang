code slow() -> text {
  run "sleep 2"
  within 1s
}

flow main() {
  x = slow()
  print "{x}"
}
