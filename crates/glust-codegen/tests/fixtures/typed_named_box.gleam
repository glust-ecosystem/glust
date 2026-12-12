//// A user type named `Box` next to a recursive type that Glust boxes
//// (patch 0079).
pub type Box(a) {
  Box(value: a, label: String)
}

pub type Tree(a) {
  Leaf
  Node(left: Tree(a), value: Box(a), right: Tree(a))
}

pub fn insert(tree: Tree(Int), x: Int) -> Tree(Int) {
  case tree {
    Leaf -> Node(Leaf, Box(x, "new"), Leaf)
    Node(l, Box(value: v, ..) as b, r) if x < v -> Node(insert(l, x), b, r)
    Node(l, b, r) -> Node(l, b, insert(r, x))
  }
}

pub fn values(tree: Tree(a)) -> List(a) {
  case tree {
    Leaf -> []
    Node(l, b, r) -> [b.value, ..values(l)] |> append(values(r))
  }
}

fn append(a: List(a), b: List(a)) -> List(a) {
  case a {
    [] -> b
    [x, ..rest] -> [x, ..append(rest, b)]
  }
}
