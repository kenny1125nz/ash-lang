interface Review {
  verdict: "approve" | "reject"
  notes: text
}

task primary(repo: text) -> Review {
  with echo
  instruct "review {repo}"
  fallback backup
}

task backup(repo: text) -> Review {
  with echo
  instruct "backup review {repo}"
}

flow main(repo: text) -> Review {
  return primary(repo)
}
