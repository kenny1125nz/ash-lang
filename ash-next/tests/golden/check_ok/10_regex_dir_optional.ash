interface Paths {
  dir_path: dir        # /^[a-z/]+$/
  opt: text            # /^[A-Z]+$/
}

flow main(p: Paths) {
  print "ok"
}
