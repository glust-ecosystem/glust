// `as` patterns and record patterns that need care in Rust (patch 0036).

pub type Shape {
  Rect(w: Int, h: Int, label: String)
  Dot
}

pub type Pt {
  Pt(x: Int, y: Int)
}

// A string literal under `as`, and a record `as` pattern whose inner pattern
// binds a String.
pub fn describe(s: Shape) -> String {
  case s {
    Rect(label: "big" as l, ..) -> l
    Rect(label: lab, ..) as r if lab == "z" -> r.label <> lab
    Rect(..) as r -> r.label
    Dot -> "dot"
  }
}

// Positional and labelled arguments mixed in one pattern.
pub fn width(s: Shape) -> Int {
  case s {
    Rect(w, label: "wide", ..) -> w * 2
    Rect(w, h, label: _) -> w + h
    Dot -> 0
  }
}

// The same names bound inside a list in one clause and outside in another.
pub fn nested(v: #(Pt, List(Pt))) -> Int {
  case v {
    #(Pt(x: 0, y: _), [Pt(x, y), ..]) -> x + y
    #(Pt(x, y) as p, []) -> x + y + p.y
    _ -> -1
  }
}
