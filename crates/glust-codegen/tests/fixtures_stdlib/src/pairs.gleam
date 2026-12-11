import gleam/pair

pub fn swapped() -> #(String, Int) {
  pair.swap(#(1, "a"))
}

pub fn bumped() -> #(Int, String) {
  pair.map_first(of: #(1, "a"), with: fn(x) { x + 1 })
}

pub fn both() -> Int {
  pair.first(#(2, 3)) + pair.second(pair.new(4, 5))
}
