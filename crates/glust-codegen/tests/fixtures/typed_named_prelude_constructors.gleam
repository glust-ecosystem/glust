// A module may define constructors named like the prelude's. In Gleam
// they shadow `Ok`, `Error`, `Some` and `None` in that module.
pub type Answer {
  Yes
  No
  Some
  Ok
}

pub type Wrapped {
  None
  Error(String)
}

pub fn answer(n: Int) -> Answer {
  case n {
    0 -> No
    1 -> Yes
    2 -> Some
    _ -> Ok
  }
}

pub fn name(a: Answer) -> String {
  case a {
    Some -> "some"
    Ok -> "ok"
    _ -> "other"
  }
}

pub fn wrap(text: String) -> Wrapped {
  case text {
    "" -> None
    _ -> Error(text)
  }
}

pub fn unwrap(w: Wrapped) -> String {
  case w {
    Error(text) -> text
    None -> ""
  }
}

pub fn all() -> List(Answer) {
  [Yes, No, Some, Ok]
}
