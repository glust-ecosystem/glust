import gleam/list
import gleam/option.{type Option, Some, None}
import gleam/int
import gleam/float
import gleam/io
import gleam/string

pub type User {
  User(name: String, age: Int)
}

pub fn names(users: List(User)) -> List(String) {
  list.map(users, fn(u) { u.name })
}

pub fn total(ages: List(Int)) -> Int {
  list.fold(ages, 0, fn(acc, a) { acc + a })
}

pub fn first_name(users: List(User)) -> Option(String) {
  list.first(users)
  |> option.from_result
  |> option.map(_, fn(u) { u.name })
}

pub fn check(users: List(User)) -> Option(List(String)) {
  case option.from_result(list.first(users)) {
    None -> None
    Some(u) -> Some(list.map(users, fn(x) { x.name }))
  }
}

pub fn describe(age: Int) -> String {
  int.to_string(age) <> " years old"
}

pub fn greet(name: String) -> String {
  string.concat(["Hello, ", name, "!"])
}

pub fn shout(name: String) -> String {
  string.uppercase(name)
}

pub fn whisper(name: String) -> String {
  string.lowercase(name)
}

pub fn main() {
  let users = [User("ann", 30), User("bob", 41)]
  io.println(int.to_string(list.length(names(users))))
  io.println(describe(list.fold(list.map(users, fn(u) { u.age }), 0, fn(a, b) { a + b })))
  io.println(float.to_string(float.ceiling(1.25)))
  // floor and ceiling return a Float, as in Gleam's stdlib (G0.39).
  let x = 3.0
  io.println(case float.floor(x) == x {
    True -> "whole"
    False -> "fraction"
  })
  io.print("ok")
  io.println(greet("world"))
  io.println(shout("hello"))
  io.println(whisper("HELLO"))
}