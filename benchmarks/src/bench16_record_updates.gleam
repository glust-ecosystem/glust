// Benchmark 16: Record updates
import gleam/io
import gleam/int
import gleam/string
import gleam/bool

pub type Point {
  Point(x: Int, y: Int)
}

pub type Person {
  Person(name: String, age: Int, email: String)
}

pub type Config {
  Config(host: String, port: Int, debug: Bool)
}

pub fn move_point(point: Point, dx: Int, dy: Int) -> Point {
  Point(x: point.x + dx, y: point.y + dy)
}

pub fn birthday(person: Person) -> Person {
  Person(..person, age: person.age + 1)
}

pub fn enable_debug(config: Config) -> Config {
  Config(..config, debug: True)
}

pub fn main() {
  let origin = Point(0, 0)
  let moved = move_point(origin, 10, 20)
  io.println("moved: (" <> int.to_string(moved.x) <> ", " <> int.to_string(moved.y) <> ")")
  
  let alice = Person("Alice", 30, "alice@example.com")
  let older = birthday(alice)
  io.println("alice age: " <> int.to_string(alice.age))
  io.println("older: " <> int.to_string(older.age))
  
  let config = Config("localhost", 8080, False)
  let debug_config = enable_debug(config)
  io.println("debug: " <> bool.to_string(debug_config.debug))
  
  // Update with expression
  let p1 = Point(1, 2)
  let p2 = Point(x: p1.x * 2, y: p1.y + 10)
  io.println("p2: (" <> int.to_string(p2.x) <> ", " <> int.to_string(p2.y) <> ")")
}