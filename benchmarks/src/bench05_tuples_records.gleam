// Benchmark 05: Tuples and records
import gleam/io
import gleam/int
import gleam/string

pub type Point {
  Point(x: Int, y: Int)
}

pub type Person {
  Person(name: String, age: Int, email: String)
}

pub type Color {
  Red
  Green
  Blue
  Rgb(r: Int, g: Int, b: Int)
}

pub fn main() {
  // Tuple access
  let point = Point(10, 20)
  io.println("point.x: " <> int.to_string(point.x))
  io.println("point.y: " <> int.to_string(point.y))
  
  // Record with named fields
  let person = Person("Alice", 30, "alice@example.com")
  io.println("name: " <> person.name)
  io.println("age: " <> int.to_string(person.age))
  io.println("email: " <> person.email)
  
  // Enum with no args
  let color1 = Red
  io.println("color1: " <> case color1 { Red -> "Red" Green -> "Green" Blue -> "Blue" Rgb(_, _, _) -> "RGB" })
  
  // Enum with args
  let color2 = Rgb(255, 128, 0)
  io.println("color2: " <> case color2 { Rgb(r, g, b) -> "RGB(" <> int.to_string(r) <> "," <> int.to_string(g) <> "," <> int.to_string(b) <> ")" _ -> "other" })
  
  // Pattern matching on records
  let describe_point = fn(p: Point) {
    case p {
      Point(0, 0) -> "origin"
      Point(x, 0) -> "on x-axis at " <> int.to_string(x)
      Point(0, y) -> "on y-axis at " <> int.to_string(y)
      Point(x, y) -> "(" <> int.to_string(x) <> "," <> int.to_string(y) <> ")"
    }
  }
  
  io.println(describe_point(Point(0, 0)))
  io.println(describe_point(Point(5, 0)))
  io.println(describe_point(Point(0, 3)))
  io.println(describe_point(Point(2, 3)))
}