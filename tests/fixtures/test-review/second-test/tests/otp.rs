mod common;

use std::time::Duration;

use common::expect_input;
use shop::otp::OtpForm;

// [test:otp/fr-001#1]
mod invalid_codes {
    use super::*;

    #[test]
    fn three_invalid_codes() {
        let mut form = OtpForm::new("424242");
        for second in 0..3 {
            form.submit("000000", Duration::from_secs(second));
        }
        assert!(form.alert().is_some());
    }

    #[test]
    fn input_over_time() {
        let mut form = OtpForm::new("424242");
        form.submit("000000", Duration::from_secs(1));
        expect_input(&form, Duration::from_secs(1), true);
        form.submit("000000", Duration::from_secs(2));
        expect_input(&form, Duration::from_secs(2), true);
        form.submit("000000", Duration::from_secs(3));
        expect_input(&form, Duration::from_secs(3), false);
        expect_input(&form, Duration::from_millis(62_999), false);
        expect_input(&form, Duration::from_secs(63), true);
    }
}
