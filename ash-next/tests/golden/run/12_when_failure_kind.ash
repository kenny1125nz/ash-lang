code fail-it() -> text {
  run "exit 1"
}

flow main() {
  x = fail-it() on failure f {
    when f.kind {
      "failed": print "was failed"
      "invalid": print "was invalid"
      "timeout": print "was timeout"
    }
    recover with "recovered"
  }
  print "{x}"
}
