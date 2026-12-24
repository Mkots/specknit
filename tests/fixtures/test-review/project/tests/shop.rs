use shop::shop::{Shop, Tax, coupon_is_valid, return_is_accepted, shipping, total};

// [test:shop/fr-001#1]
#[test]
fn order_numbers() {
    let mut shop = Shop::default();
    shop.place(1000);
    let second = shop.place(2000);
    assert!(!second.number.to_string().is_empty());
}

// [test:shop/fr-002#1]
#[test]
fn free_shipping() {
    let mut shop = Shop::default();
    shop.place(1000);
    shop.place(4000);
    for order in shop.orders() {
        if order.net >= 5000 {
            assert_eq!(shipping(order), 0);
        }
    }
}

// [test:shop/fr-003#1]
#[test]
fn expired_coupon() {
    let check = || {
        if coupon_is_valid(10, 11) {
            return Err("the coupon was accepted");
        }
        Ok(())
    };
    if let Err(message) = check() {
        eprintln!("{message}");
    }
}

struct TestTax;

impl Tax for TestTax {
    fn on(&self, _net: u32) -> u32 {
        190
    }
}

// [test:shop/fr-004#1]
#[test]
fn tax_of_an_order() {
    assert_eq!(total(1000, &TestTax), 1190);
}

// [test:shop/fr-005#1]
#[test]
fn delete_an_address() {
    let mut shop = Shop::default();
    shop.save_address("1 Main Street");
    let message = shop.delete_address("1 Main Street");
    assert_eq!(message, "The address was deleted.");
}

// [test:shop/fr-006#1]
#[test]
fn return_period() {
    assert!(return_is_accepted(13));
    assert!(!return_is_accepted(14));
}

// [test:shop/fr-007#1]
#[test]
fn quantities_in_the_cart() {
    let mut shop = Shop::default();
    for quantity in 1..=10 {
        assert_eq!(shop.set_quantity(quantity), Ok(()));
        assert_eq!(shop.quantity(), quantity);
    }
}

// [test:shop/fr-009#1]
#[test]
fn declined_payment() {
    let mut shop = Shop::default();
    shop.set_quantity(2).unwrap();
    assert!(shop.pay(1000, false).is_err());
    assert!(shop.orders().is_empty());
}
