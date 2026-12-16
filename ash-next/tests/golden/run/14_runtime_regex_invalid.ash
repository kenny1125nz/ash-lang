interface Item {
  name: text   # /^[a-z]+$/
}

code get() -> Item {
  run "printf '{{\"name\": \"BAD\"}'"
}

flow main() {
  x = get()
  print "{x.name}"
}
