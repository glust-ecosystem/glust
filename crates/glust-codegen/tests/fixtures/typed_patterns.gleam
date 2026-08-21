// Regression fixture for pattern-matching codegen bugs fixed in the typed
// pipeline:
//   - String literal patterns matched against owned `String` subjects
//     (E0308: `expected String, found &str`) -> fresh var + equality guard.
//   - `Nil` constructor in patterns (was "unknown constructor in pattern")
//     -> maps to Rust unit `()`.
//   - List patterns against `List` subjects (E0529: slice pattern on `Vec`)
//     -> `match subject.as_slice()`, bindings become references that are
//     deref'd/cloned on use.

pub fn match_string(s: String) -> String {
  case s {
    "a" -> "got a"
    "b" -> "got b"
    _ -> "other"
  }
}

pub fn label(parts: List(String)) -> String {
  case parts {
    ["totp", name] -> name
    [name] -> name
    [] -> "empty"
    _ -> "unknown"
  }
}

pub fn empty() -> Nil {
  Nil
}

pub fn describe_unit(x: Nil) -> String {
  case x {
    Nil -> "nil"
  }
}

pub fn is_done(result: Result(Nil, String)) -> Bool {
  case result {
    Ok(Nil) -> True
    Ok(_) -> False
    Error(_) -> False
  }
}

pub fn classify_status(code: Int) -> String {
  case code {
    200 -> "ok"
    404 if code > 100 -> "not found"
    _ -> "unknown"
  }
}