type Verdict = "approve" | "revise" | "reject"

flow main(v: Verdict) {
  when v {
    "approve": print "ok"
    "revise": print "no"
  }
}
