pub fn header(n: Int, flags: Int) -> BitArray {
  <<"NV":utf8, n:16, flags:32-little, 7:size(3)-unit(8)>>
}

pub fn read(b: BitArray) -> #(Int, Int, Int) {
  case b {
    <<"NV":utf8, n:16, flags:32-little, tail:24, _:bytes>> -> #(n, flags, tail)
    <<0x1F:16, delta:8-signed, _:bits>> -> #(delta, 0, 0)
    _ -> #(0, 0, 0)
  }
}
