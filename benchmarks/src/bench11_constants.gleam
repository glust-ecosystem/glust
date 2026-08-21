// Benchmark 11: Module constants
import gleam/io
import gleam/float
import gleam/int

const pi = 3.14159
const app_name = "MyApp"
const max_users = 100
const pi_string = "3.14159"

pub fn main() {
  io.println("pi: " <> float.to_string(pi))
  io.println("app_name: " <> app_name)
  io.println("max_users: " <> int.to_string(max_users))
  io.println("pi_string: " <> pi_string)
  
  // Use in calculations
  let radius = 5.0
  let area = pi *. radius *. radius
  io.println("area: " <> float.to_string(area))
}