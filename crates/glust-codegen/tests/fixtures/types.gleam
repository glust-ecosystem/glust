pub type Color {
  Red
  Green
  Blue
}

pub type Shape {
  Circle(Float)
  Rectangle(Float, Float)
}

pub type User {
  User(id: Int, name: String)
}

pub type Box(a) {
  Box(value: a)
}

pub fn color_to_hex(color: Color) -> String {
  case color {
    Red -> "#f00"
    Green -> "#0f0"
    Blue -> "#00f"
  }
}

pub fn area(shape: Shape) -> Float {
  case shape {
    Circle(radius) -> 3.14159 *. radius *. radius
    Rectangle(w, h) -> w *. h
  }
}

pub fn describe(user: User) -> String {
  case user {
    User(id: _, name: user_name) -> "name: " <> user_name
  }
}

pub fn rename(user: User, new_name: String) -> User {
  User(id: user.id, name: new_name)
}

pub fn double(boxed: Box(Int)) -> Box(Int) {
  Box(value: boxed.value * 2)
}

pub fn unwrap_string(boxed: Box(String)) -> String {
  case boxed {
    Box(value: value) -> value
  }
}

pub fn named_tuple_into(shape: Shape) -> #(Float, Float) {
  case shape {
    Rectangle(w, h) -> #(w, h)
    Circle(radius) -> #(radius, radius)
  }
}