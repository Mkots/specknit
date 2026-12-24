use std::time::Duration;

use shop::otp::OtpForm;

#[track_caller]
pub fn expect_input(form: &OtpForm, now: Duration, enabled: bool) {
    assert_eq!(form.input_enabled(now), enabled, "after {now:?}");
}
