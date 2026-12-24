//! Prices are in cents, days are counted from any fixed day.

#[derive(Default)]
pub struct Shop {
    orders: Vec<Order>,
    cart: u32,
    addresses: Vec<String>,
}

pub struct Order {
    pub number: usize,
    pub net: u32,
}

pub trait Tax {
    fn on(&self, net: u32) -> u32;
}

pub struct StandardTax;

impl Tax for StandardTax {
    // [impl:shop/fr-004#1]
    fn on(&self, net: u32) -> u32 {
        net * 19 / 100
    }
}

pub fn total(net: u32, tax: &dyn Tax) -> u32 {
    net + tax.on(net)
}

// [impl:shop/fr-002#1]
pub fn shipping(order: &Order) -> u32 {
    if order.net >= 5000 { 0 } else { 490 }
}

// [impl:shop/fr-003#1]
pub fn coupon_is_valid(last_day: u32, today: u32) -> bool {
    today <= last_day
}

// [impl:shop/fr-006#1]
pub fn return_is_accepted(days_since_delivery: u32) -> bool {
    days_since_delivery < 14
}

impl Shop {
    // [impl:shop/fr-001#1]
    pub fn place(&mut self, net: u32) -> &Order {
        let number = self.orders.len() + 1;
        self.orders.push(Order { number, net });
        &self.orders[self.orders.len() - 1]
    }

    pub fn orders(&self) -> &[Order] {
        &self.orders
    }

    // [impl:shop/fr-007#1]
    pub fn set_quantity(&mut self, quantity: u32) -> Result<(), &'static str> {
        if !(1..=10).contains(&quantity) {
            return Err("Choose from 1 to 10.");
        }
        self.cart = quantity;
        Ok(())
    }

    pub fn quantity(&self) -> u32 {
        self.cart
    }

    // [impl:shop/fr-009#1]
    pub fn pay(&mut self, net: u32, is_approved: bool) -> Result<(), &'static str> {
        if !is_approved {
            return Err("The payment was declined.");
        }
        self.place(net);
        self.cart = 0;
        Ok(())
    }

    pub fn save_address(&mut self, address: &str) {
        self.addresses.push(address.to_string());
    }

    pub fn addresses(&self) -> &[String] {
        &self.addresses
    }

    // [impl:shop/fr-005#1]
    pub fn delete_address(&mut self, address: &str) -> &'static str {
        self.addresses.retain(|saved| saved != address);
        "The address was deleted."
    }
}
