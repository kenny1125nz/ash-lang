flow echo-item(item: text) -> text {
  return item
}

flow main(items: text[]) -> text[] {
  results = for each item in items: echo-item(item)

  up to 3 times {
    print "try"
    done
  } otherwise: print "never"

  return results
}
