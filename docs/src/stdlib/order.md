# gleam/order

Comparison ordering type.

## Type

```gleam
pub type Order {
  Lt
  Eq
  Gt
}
```

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `compare` | `(a, a) -> Order` | Compare two values |
| `negate` | `(Order) -> Order` | Flip ordering |
| `to_int` | `(Order) -> Int` | Convert to -1/0/1 |
| `from_int` | `(Int) -> Order` | Convert from int |
| `inverse` | `(Order) -> Order` | Same as negate |
| `max` | `(Order, Order) -> Order` | Larger of two |
| `min` | `(Order, Order) -> Order` | Smaller of two |

## Example

```gleam
import gleam/order.{Lt, Eq, Gt}

pub fn main() -> Nil {
  let ord = order.compare(1, 2)
  case ord {
    Lt -> io.println("Less than")
    Eq -> io.println("Equal")
    Gt -> io.println("Greater than")
  }
}
```

**Note**: Use destructured imports (`import gleam/order.{Lt, Eq, Gt}`) rather than qualified constructors (`order.Lt`) due to a type inference limitation.
