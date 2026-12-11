// Division by zero, `<>` in constants, and `<>` in guards (patch 0037).

const limit = 9

const half = 4

const ratio = 0.25

const name = "world"

const greeting = "hello" <> ", " <> name

pub fn divide(a: Int, b: Int) -> #(Int, Int, Int) {
  #(a / b, a % b, a / half)
}

pub fn scale(x: Float, y: Float) -> Float {
  x /. y +. ratio
}

pub fn label(who: String, n: Int) -> String {
  case who {
    _ if who <> "!" == "hi!" -> greeting
    _ if n / 0 == 0 && n > limit -> "big"
    _ -> who
  }
}
