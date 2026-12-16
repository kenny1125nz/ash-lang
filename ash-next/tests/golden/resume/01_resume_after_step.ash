input name: text = "resume"

code step-one(v: text) -> text {
  run "printf one"
}

code step-two(v: text) -> text {
  run "printf two"
}

flow main() -> text {
  a = step-one(name)
  b = step-two(a)
  print "done {b}"
  return b
}
