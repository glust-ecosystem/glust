import gleam/list
import gleam/string

pub fn exclaim(s: String) -> String {
  s <> "!"
}

pub fn count(s: String) -> Int {
  list.length(string.split(s, " "))
}
