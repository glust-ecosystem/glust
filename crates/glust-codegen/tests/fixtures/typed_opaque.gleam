pub opaque type Secret {
  Secret(value: Int)
}

pub fn make_secret(n: Int) -> Secret {
  Secret(n)
}

pub fn reveal(secret: Secret) -> Int {
  case secret {
    Secret(value) -> value
  }
}
