type Verdict = "approve" | "reject"

input v: Verdict = "approve"

flow main() {
  when v {
    "approve": print "approved"
    "reject": print "rejected"
  }
}
