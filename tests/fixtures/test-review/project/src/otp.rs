use std::time::Duration;

const ATTEMPTS: u32 = 3;
const LOCKOUT: Duration = Duration::from_secs(60);

/// The form for a one-time password. Times count from when it was opened.
pub struct OtpForm {
    code: String,
    failures: u32,
    locked_until: Option<Duration>,
    alert: Option<&'static str>,
}

impl OtpForm {
    pub fn new(code: &str) -> Self {
        Self {
            code: code.to_string(),
            failures: 0,
            locked_until: None,
            alert: None,
        }
    }

    // [impl:otp/fr-001#1]
    pub fn submit(&mut self, code: &str, now: Duration) -> bool {
        if !self.input_enabled(now) {
            return false;
        }
        if code == self.code {
            self.failures = 0;
            self.alert = None;
            return true;
        }
        self.alert = Some("This code is not valid.");
        self.failures += 1;
        if self.failures == ATTEMPTS {
            self.failures = 0;
            self.locked_until = Some(now + LOCKOUT);
        }
        false
    }

    pub fn input_enabled(&self, now: Duration) -> bool {
        self.locked_until.is_none_or(|end| now >= end)
    }

    pub fn alert(&self) -> Option<&str> {
        self.alert
    }
}
