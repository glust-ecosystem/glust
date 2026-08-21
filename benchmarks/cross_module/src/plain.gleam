// benchmarks/cross_module/src/plain.gleam
import shapes

pub fn plain_run() {
  let p = shapes.Point(1, 2)
  io.println("plain: (" <> int.to_string(p.x) <> ", " <> int.to_string(p.y) <> ")")
}