//// String literals with a line break typed inside them, `\f`, and
//// braces in an assertion message (patch 0084).
pub const heading = "Chapter
One"

pub fn poem() -> String {
  "roses
    are red\f"
}

pub fn kind(text: String) -> Int {
  case text {
    "a
b" -> 1
    "\f" -> 2
    "x
y" <> rest -> 3 + case rest { "" -> 0 _ -> 1 }
    _ -> 0
  }
}

pub fn need(r: Result(Int, Nil)) -> Int {
  let assert Ok(n) = r as "need {n} and {{}} 100%"
  n
}
