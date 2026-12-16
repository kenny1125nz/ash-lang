type Plan = like @../samples/plan.json

flow main(p: Plan) {
  print "{p.module}"
}
