type Answer = "yes" | "no"

flow main(repo: text) -> Answer {
  a = do "Is {repo} ready?" with echo model "m" think "low" -> Answer
  return a
}
