use std::cell::Cell;

// [impl:app/fr-001#1]
/// The only code of the first requirement.
#[must_use]
pub fn double(value: u32) -> u32 {
    value * 2
}

pub struct Counter(Cell<u32>);

impl Counter {
    pub fn new() -> Self {
        Self(Cell::new(0))
    }

    // [impl:app/fr-002#1]
    pub fn increase(&self) -> u32 {
        fn never() -> u32 {
            unreachable!()
        }
        if self.0.get() > 9 {
            return never();
        }
        self.0.set(self.0.get() + 1);
        self.0.get()
    }
}

// [impl:app/fr-003#1]
pub fn same_name() -> &'static str {
    "same"
}

// [impl:app/fr-004#1]
pub fn largest<T: PartialOrd>(first: T, second: T) -> T {
    if first > second { first } else { second }
}

// [impl:app/fr-005#1]
pub const LIMIT: u32 = 10;

// [impl:app/fr-006#1]
#[cfg(windows)]
pub fn only_on_windows() {}

macro_rules! define {
    ($name:ident) => {
        pub fn $name() {}
    };
}

// [impl:app/fr-007#1]
define!(from_a_macro);

// [impl:app/fr-008#1]
pub async fn later() -> u32 {
    1
}

// [impl:app/fr-009#1]
pub const fn at_compile_time() -> u32 {
    3
}
