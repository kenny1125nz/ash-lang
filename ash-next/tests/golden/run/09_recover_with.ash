code might-fail() -> text {
  run "exit 1"
}

flow main() -> text {
  x = might-fail() on failure: recover with "safe"
  print "x={x}"
  return x
}
