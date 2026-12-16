type Status = "ok" | "retry" | "stop"

flow main(v: Status) -> Status {
  when v {
    "ok": return "ok"
    "retry": return "retry"
    "stop": return "stop"
  }
}
