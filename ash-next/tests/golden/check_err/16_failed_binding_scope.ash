code get-it() -> text {
  run "printf hi"
}

flow main() -> text {
  x = get-it() on failure f {
    print "{x}"
    recover with "fallback"
  }
  return x
}
