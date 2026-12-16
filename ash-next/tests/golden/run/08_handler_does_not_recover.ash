flow inner() {
  fail "inner-failed"
}

flow main() {
  inner() on failure f {
    print "caught: {f.reason}"
  }
  print "not reached"
}
