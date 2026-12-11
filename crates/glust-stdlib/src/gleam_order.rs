//! Rust implementation of `gleam/order`.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Order {
    Lt,
    Eq,
    Gt,
}

pub fn compare<T: PartialOrd>(a: T, b: T) -> Order {
    match a.partial_cmp(&b) {
        Some(std::cmp::Ordering::Less) => Order::Lt,
        Some(std::cmp::Ordering::Equal) => Order::Eq,
        Some(std::cmp::Ordering::Greater) => Order::Gt,
        None => Order::Eq,
    }
}

pub fn negate(order: Order) -> Order {
    match order {
        Order::Lt => Order::Gt,
        Order::Eq => Order::Eq,
        Order::Gt => Order::Lt,
    }
}

pub fn to_int(order: Order) -> i64 {
    match order {
        Order::Lt => -1,
        Order::Eq => 0,
        Order::Gt => 1,
    }
}

pub fn from_int(int: i64) -> Order {
    match int {
        x if x < 0 => Order::Lt,
        0 => Order::Eq,
        _ => Order::Gt,
    }
}

pub fn inverse(order: Order) -> Order {
    negate(order)
}

pub fn max(a: Order, b: Order) -> Order {
    match (a, b) {
        (Order::Gt, _) | (_, Order::Gt) => Order::Gt,
        (Order::Eq, _) | (_, Order::Eq) => Order::Eq,
        _ => Order::Lt,
    }
}

pub fn min(a: Order, b: Order) -> Order {
    match (a, b) {
        (Order::Lt, _) | (_, Order::Lt) => Order::Lt,
        (Order::Eq, _) | (_, Order::Eq) => Order::Eq,
        _ => Order::Gt,
    }
}

/// Gleam's `order.break_tie`: `other` decides only when `order` is `Eq`.
pub fn break_tie(order: Order, other: Order) -> Order {
    match order {
        Order::Eq => other,
        _ => order,
    }
}

pub fn lazy_break_tie(order: Order, comparison: impl Fn() -> Order) -> Order {
    match order {
        Order::Eq => comparison(),
        _ => order,
    }
}

/// Gleam's `order.reverse`: the same comparison with its arguments swapped.
pub fn reverse<A>(orderer: impl Fn(A, A) -> Order) -> impl Fn(A, A) -> Order {
    move |a, b| orderer(b, a)
}

#[cfg(test)]
mod tie_tests {
    use super::*;

    #[test]
    fn ties_and_reversal() {
        assert_eq!(break_tie(Order::Eq, Order::Lt), Order::Lt);
        assert_eq!(break_tie(Order::Gt, Order::Lt), Order::Gt);
        assert_eq!(lazy_break_tie(Order::Eq, || Order::Gt), Order::Gt);
        let by_number = |a: i64, b: i64| if a < b { Order::Lt } else if a > b { Order::Gt } else { Order::Eq };
        assert_eq!(reverse(by_number)(1, 2), Order::Gt);
    }
}
