llm fast {
  provider "openai"
  model "gpt-5-mini"
  think "low"
}

flow main() {
  answer = ask "hello" with fast -> text
  print "{answer}"
}
