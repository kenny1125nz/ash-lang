code get() -> file {
  run "printf /no/such/ash-next-file"
}

flow main() {
  f = get()
  print "{f}"
}
