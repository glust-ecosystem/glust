//// Calling a function kept in a record field or a tuple (patch 0080).
pub type Rule {
  Rule(name: String, check: fn(String) -> Bool)
}

pub fn passes(rule: Rule, text: String) -> Bool {
  rule.check(text)
}

pub fn not_empty() -> Rule {
  Rule("not empty", fn(s) { s != "" })
}

pub fn apply_pair(pair: #(fn(Int) -> Int, Int)) -> Int {
  pair.0(pair.1)
}
