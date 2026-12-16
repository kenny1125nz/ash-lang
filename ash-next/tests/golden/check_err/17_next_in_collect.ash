flow process(item: text) -> text {
  return item
}

flow main(items: text[]) -> text[] {
  out = for each item in items: process(item) on failure f {
    next
  }
  return out
}
