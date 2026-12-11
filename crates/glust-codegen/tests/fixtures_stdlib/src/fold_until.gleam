//// `list.fold_until` and `ContinueOrStop` (patch 0062).
import gleam/int
import gleam/io
import gleam/list.{Continue, Stop}

pub fn run() -> Nil {
  let total =
    list.fold_until([1, 2, 3, 4], 0, fn(acc, x) {
      case x > 2 {
        True -> Stop(acc)
        False -> Continue(acc + x)
      }
    })
  io.println(int.to_string(total))
  let all =
    list.fold_until(over: [5, 6], from: 1, with: fn(acc, x) {
      list.Continue(acc * x)
    })
  io.println(int.to_string(all))
}
