use "../modules/clash.ash"

flow helper() -> text {
  return "root"
}

flow main() -> text {
  return helper()
}
