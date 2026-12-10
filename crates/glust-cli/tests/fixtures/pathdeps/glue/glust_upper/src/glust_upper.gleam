import glust_text/words

@external(erlang, "ports_upper", "upper")
fn upper(s: String) -> String

/// Uppercase text and add an exclamation mark.
pub fn shout(s: String) -> String {
  words.exclaim(upper(s))
}
