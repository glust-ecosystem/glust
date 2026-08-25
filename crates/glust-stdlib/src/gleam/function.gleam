pub fn identity(x: a) -> a {
  todo
}

pub fn compose(fun1: fn(a) -> b, fun2: fn(b) -> c) -> fn(a) -> c {
  todo
}

pub fn constant(value: a) -> fn(b) -> a {
  todo
}

pub fn flip(fun: fn(a, b) -> c) -> fn(b, a) -> c {
  todo
}

pub fn negate(predicate: fn(a) -> Bool) -> fn(a) -> Bool {
  todo
}

pub fn tap(value: a, side: fn(a) -> b) -> a {
  todo
}

pub fn apply(value: a, fun: fn(a) -> b) -> b {
  todo
}

pub fn once(fun: fn(a) -> b) -> fn(a) -> b {
  todo
}
