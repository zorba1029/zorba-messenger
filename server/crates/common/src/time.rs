//! Timestamp utilities with millisecond precision
//!
//! All timestamps in the system use unix milliseconds for consistency.

use chrono::{DateTime, Utc};

/// Get current timestamp in unix milliseconds
pub fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

/// Convert DateTime to unix milliseconds
pub fn to_ms(dt: DateTime<Utc>) -> i64 {
    dt.timestamp_millis()
}

/// Convert unix milliseconds to DateTime
pub fn from_ms(ms: i64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp_millis(ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_now_ms() {
        let ts1 = now_ms();
        std::thread::sleep(Duration::from_millis(10));
        let ts2 = now_ms();

        assert!(ts2 > ts1);
        assert!(ts2 - ts1 >= 10);
    }

    #[test]
    fn test_to_ms_from_ms_roundtrip() {
        let now = Utc::now();
        let ms = to_ms(now);
        let parsed = from_ms(ms).expect("Failed to parse timestamp");

        // Should be equal to millisecond precision
        assert_eq!(now.timestamp_millis(), parsed.timestamp_millis());
    }

    #[test]
    fn test_from_ms_epoch() {
        let epoch = from_ms(0).expect("Failed to parse epoch");
        assert_eq!(epoch.timestamp(), 0);
    }

    #[test]
    fn test_from_ms_future() {
        // Year 2100
        let future_ms = 4_102_444_800_000i64;
        let dt = from_ms(future_ms).expect("Failed to parse future timestamp");
        assert_eq!(dt.timestamp_millis(), future_ms);
    }

    #[test]
    fn test_now_ms_is_positive() {
        let ts = now_ms();
        assert!(ts > 0);
        // Should be after 2020
        assert!(ts > 1_577_836_800_000);
    }
}
