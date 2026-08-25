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
