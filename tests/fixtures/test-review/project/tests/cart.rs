use shop::shop::Shop;

// [test:shop/fr-007-limits#1]
#[test]
fn other_quantities() {
    let mut shop = Shop::default();
    shop.set_quantity(3).unwrap();
    for quantity in [0, 11, u32::MAX] {
        assert!(shop.set_quantity(quantity).is_err());
        assert_eq!(shop.quantity(), 3);
    }
}
