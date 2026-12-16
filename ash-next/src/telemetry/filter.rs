use regex::Regex;

use super::event::TelemetryEvent;

pub struct Filter {
    topic_include: Vec<Regex>,
    topic_exclude: Vec<Regex>,
    agent_include: Vec<Regex>,
    agent_exclude: Vec<Regex>,
    model_include: Vec<Regex>,
    model_exclude: Vec<Regex>,
    pub capture_payload: bool,
}

impl Filter {
    pub fn new(rules: Option<&str>) -> Self {
        let mut topic_include = Vec::new();
        let mut topic_exclude = Vec::new();
        let mut agent_include = Vec::new();
        let mut agent_exclude = Vec::new();
        let mut model_include = Vec::new();
        let mut model_exclude = Vec::new();
        let mut capture_payload = false;

        if let Some(rules) = rules {
            for token in rules.split(',') {
                let token = token.trim();
                if token.is_empty() {
                    continue;
                }
                if let Some(rest) = token.strip_prefix("topic=") {
                    topic_include.push(pat_to_regex(rest));
                } else if let Some(rest) = token.strip_prefix("topic!=") {
                    topic_exclude.push(pat_to_regex(rest));
                } else if let Some(rest) = token.strip_prefix("agent=") {
                    agent_include.push(pat_to_regex(rest));
                } else if let Some(rest) = token.strip_prefix("agent!=") {
                    agent_exclude.push(pat_to_regex(rest));
                } else if let Some(rest) = token.strip_prefix("model=") {
                    model_include.push(pat_to_regex(rest));
                } else if let Some(rest) = token.strip_prefix("model!=") {
                    model_exclude.push(pat_to_regex(rest));
                } else if token == "payload:true" {
                    capture_payload = true;
                } else if token == "payload:false" {
                    capture_payload = false;
                }
            }
        }

        Self {
            topic_include,
            topic_exclude,
            agent_include,
            agent_exclude,
            model_include,
            model_exclude,
            capture_payload,
        }
    }

    pub fn accept(&self, event: &TelemetryEvent) -> bool {
        let topic = event.kind.as_str();
        if matches_any(topic, &self.topic_exclude) {
            return false;
        }
        if !self.topic_include.is_empty() && !matches_any(topic, &self.topic_include) {
            return false;
        }
        if let Some(agent) = event.payload.get("agent").and_then(|v| v.as_str()) {
            if !agent.is_empty() {
                if matches_any(agent, &self.agent_exclude) {
                    return false;
                }
                if !self.agent_include.is_empty() && !matches_any(agent, &self.agent_include) {
                    return false;
                }
            }
        }
        if let Some(model) = event.payload.get("model").and_then(|v| v.as_str()) {
            if !model.is_empty() {
                if matches_any(model, &self.model_exclude) {
                    return false;
                }
                if !self.model_include.is_empty() && !matches_any(model, &self.model_include) {
                    return false;
                }
            }
        }
        true
    }
}

fn pat_to_regex(pattern: &str) -> Regex {
    let mut out = String::from("^");
    for ch in pattern.chars() {
        match ch {
            '*' => out.push_str(".*"),
            '.' => out.push_str("\\."),
            other => out.push(other),
        }
    }
    out.push('$');
    Regex::new(&out).unwrap_or_else(|_| Regex::new("^$").unwrap())
}

fn matches_any(value: &str, patterns: &[Regex]) -> bool {
    patterns.iter().any(|pattern| pattern.is_match(value))
}
