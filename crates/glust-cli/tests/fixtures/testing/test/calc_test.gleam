import calc

pub fn add_test() {
  let assert 5 = calc.add(2, 3)
}

pub fn add_zero_test() {
  let assert 7 = calc.add(7, 0)
}

pub fn wrong_sum_test() {
  let assert 6 = calc.add(2, 3)
}

pub fn panics_with_message_test() {
  panic as "boom"
}

// Not a test: takes an argument.
pub fn helper_test(x: Int) -> Int {
  x
}

// Not a test: private.
fn private_test() {
  panic
}
