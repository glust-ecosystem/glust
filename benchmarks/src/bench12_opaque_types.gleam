// Benchmark 12: Opaque types
import gleam/io
import gleam/int
import gleam/string

pub opaque type Secret {
  Secret(value: String)
}

pub fn make_secret(value: String) -> Secret {
  Secret(value)
}

pub fn reveal(secret: Secret) -> String {
  case secret {
    Secret(value) -> value
  }
}

pub opaque type UserId {
  UserId(id: Int)
}

pub fn new_user_id(id: Int) -> UserId {
  UserId(id)
}

pub fn get_user_id(user_id: UserId) -> Int {
  case user_id {
    UserId(id) -> id
  }
}

pub fn main() {
  let secret = make_secret("super secret")
  io.println("secret revealed: " <> reveal(secret))
  
  let user_id = new_user_id(42)
  io.println("user id: " <> int.to_string(get_user_id(user_id)))
}