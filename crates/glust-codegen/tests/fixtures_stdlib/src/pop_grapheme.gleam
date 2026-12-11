//// `string.pop_grapheme` (patch 0063).
import gleam/string

pub fn head(s: String) -> String {
  case string.pop_grapheme(s) {
    Ok(#(first, _)) -> first
    Error(Nil) -> ""
  }
}
