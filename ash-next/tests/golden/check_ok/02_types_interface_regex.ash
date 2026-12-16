type Tier = "architectural" | "component" | "leaf"

interface Plan {
  module: text         # /^[a-z][a-z0-9-]*$/
  tier: Tier
  config: file         # /\.json$/
  notes?: text
}

flow main(plan: Plan) {
  print "plan ready"
}
