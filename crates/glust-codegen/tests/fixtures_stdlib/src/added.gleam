//// Functions added to Glust's stdlib in patch 0033, with Gleam's labels, and
//// `None` whose type nothing fixes (patch 0034). Checked by `cargo check`.
import gleam/int
import gleam/list
import gleam/option.{type Option, None, Some}

pub type Scene {
  Scene(chapter: Int, title: String)
}

pub fn lists(scenes: List(Scene)) -> List(List(Scene)) {
  let _ = list.count(scenes, where: fn(s) { s.chapter == 1 })
  let _ = list.unique(scenes)
  let _ = list.partition(scenes, with: fn(s) { s.chapter == 2 })
  let _ = list.key_find([#("a", 1)], find: "a")
  let _ = list.fold(over: [1, 2], from: 0, with: int.add)
  let _ = list.scan(over: [1, 2], from: 0, with: int.add)
  let _ = list.try_map(["1"], with: int.parse)
  let _ = list.max([1, 2], with: int.compare)
  list.chunk(scenes, by: fn(s) { s.chapter })
}

pub fn ints() -> Result(Int, Nil) {
  let _ = int.sum([1, 2])
  let _ = int.to_base_string(255, 16)
  let _ = int.digits(234, 10)
  int.modulo(-13, by: 4)
}

pub fn options() -> Result(Int, String) {
  let _ = option.all([Some(1), None])
  let _ = option.values([Some(1), None])
  let _ = option.lazy_unwrap(None, or: fn() { 7 })
  option.to_result(None, "missing")
}

pub fn free_none() -> Result(Option(Int), String) {
  case option.to_result(option.None, "missing") {
    Ok(_) -> Ok(None)
    Error(e) -> Error(e)
  }
}
