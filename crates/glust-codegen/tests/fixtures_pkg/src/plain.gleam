import shapes

pub fn plain_shift(p: shapes.Point, dx: Int) -> shapes.Point {
  shapes.Point(p.x + dx, p.y)
}
