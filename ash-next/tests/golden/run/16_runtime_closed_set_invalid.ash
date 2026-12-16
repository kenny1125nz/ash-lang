type Verdict = "yes" | "no"

code get() -> Verdict {
  run "printf '\"maybe\"'"
}

flow main() {
  v = get()
  print "{v}"
}
