input items: text[] = ["a", "b"]

flow main() {
  for each item in items {
    if item is "a": next
    print "kept {item}"
  }
}
