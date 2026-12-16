task quick(repo: text) {
  instruct "Summarize {repo}"
}

flow main(repo: text) {
  quick(repo)
}
