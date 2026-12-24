use std::time::Duration;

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
}
