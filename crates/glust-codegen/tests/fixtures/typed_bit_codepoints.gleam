pub fn first(b: BitArray) -> Result(#(UtfCodepoint, BitArray), Nil) {
  case b {
    <<c:utf8_codepoint, rest:bytes>> -> Ok(#(c, rest))
    _ -> Error(Nil)
  }
}

pub fn framed(b: BitArray) -> Int {
  case b {
    <<1, c:utf8_codepoint, _:utf8_codepoint, 2>> if c == c -> 2
    <<1, _:utf8_codepoint, 2>> -> 1
    <<tag:bytes-size(2), _:bits-size(16), rest:bytes>> if tag == rest -> 3
    _ -> 0
  }
}

pub fn encode(c: UtfCodepoint) -> BitArray {
  <<c:utf8_codepoint, "!":utf8>>
}
