//! Stateless helpers to verify inbound Modiva webhook deliveries.
//!
//! The signature header is `t=<unixSeconds>,v1=<hex>`. The signed string is
//! `"{t}.{rawBody}"`, HMAC-SHA256'd with your endpoint secret. Pass the **raw**
//! request body exactly as received — do not re-serialize it.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::error::{ModivaError, Result};
use crate::types::WebhookEvent;

type HmacSha256 = Hmac<Sha256>;

/// The default replay-protection window: signatures older than 5 minutes are
/// rejected.
pub const DEFAULT_TOLERANCE: Duration = Duration::from_secs(5 * 60);

struct ParsedSignature {
    timestamp: i64,
    v1: String,
}

fn parse_signature(header: &str) -> Option<ParsedSignature> {
    let mut timestamp = None;
    let mut v1 = None;
    for part in header.split(',') {
        let (k, val) = part.split_once('=')?;
        match k.trim() {
            "t" => timestamp = val.trim().parse::<i64>().ok(),
            "v1" => v1 = Some(val.trim().to_string()),
            _ => {}
        }
    }
    Some(ParsedSignature {
        timestamp: timestamp?,
        v1: v1?,
    })
}

/// Verify a webhook delivery.
///
/// Returns `false` on any mismatch — a missing/malformed header, an expired
/// timestamp (older than `tolerance`), or a signature that does not match.
/// The HMAC comparison is constant-time.
///
/// ```
/// use std::time::Duration;
/// let valid = modiva::webhooks::verify(
///     "{}",
///     Some("t=9999999999,v1=deadbeef"),
///     "whsec_test",
///     Duration::from_secs(300),
/// );
/// // (false here — `deadbeef` is not the real HMAC)
/// assert!(!valid);
/// ```
pub fn verify(
    raw_body: &str,
    signature_header: Option<&str>,
    secret: &str,
    tolerance: Duration,
) -> bool {
    let header = match signature_header {
        Some(h) => h,
        None => return false,
    };
    let parsed = match parse_signature(header) {
        Some(p) => p,
        None => return false,
    };

    // Replay protection: reject timestamps outside the tolerance window.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    if (now - parsed.timestamp).unsigned_abs() > tolerance.as_secs() {
        return false;
    }

    // The provided digest must be valid hex of the right length.
    let provided = match hex::decode(&parsed.v1) {
        Ok(bytes) => bytes,
        Err(_) => return false,
    };

    let signed = format!("{}.{}", parsed.timestamp, raw_body);
    let mut mac = match HmacSha256::new_from_slice(secret.as_bytes()) {
        Ok(m) => m,
        Err(_) => return false,
    };
    mac.update(signed.as_bytes());

    // `verify_slice` is constant-time and also checks the length.
    mac.verify_slice(&provided).is_ok()
}

/// Verify a delivery and parse it into a typed [`WebhookEvent`], erroring on an
/// invalid signature — the convenient one-call path for webhook handlers.
pub fn construct_event(
    raw_body: &str,
    signature_header: Option<&str>,
    secret: &str,
    tolerance: Duration,
) -> Result<WebhookEvent> {
    if !verify(raw_body, signature_header, secret, tolerance) {
        return Err(ModivaError::Authentication(Box::new(
            crate::error::ApiErrorDetail {
                status: 0,
                code: Some("INVALID_SIGNATURE".to_string()),
                message: "invalid Modiva webhook signature".to_string(),
                details: None,
                request_id: None,
            },
        )));
    }
    serde_json::from_str(raw_body).map_err(|e| ModivaError::Decode(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(timestamp: i64, body: &str, secret: &str) -> String {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(format!("{timestamp}.{body}").as_bytes());
        let digest = mac.finalize().into_bytes();
        format!("t={timestamp},v1={}", hex::encode(digest))
    }

    fn now() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
    }

    #[test]
    fn verify_accepts_a_valid_recent_signature() {
        let body = r#"{"id":"evt_1","type":"post.published","createdAt":"2026-01-01T00:00:00Z","data":{}}"#;
        let secret = "whsec_test";
        let header = sign(now(), body, secret);
        assert!(verify(body, Some(&header), secret, DEFAULT_TOLERANCE));
    }

    #[test]
    fn verify_rejects_a_tampered_body() {
        let secret = "whsec_test";
        let header = sign(now(), "original", secret);
        assert!(!verify(
            "tampered",
            Some(&header),
            secret,
            DEFAULT_TOLERANCE
        ));
    }

    #[test]
    fn verify_rejects_an_old_timestamp() {
        let body = "{}";
        let secret = "whsec_test";
        // 10 minutes ago — outside the 5-minute window.
        let header = sign(now() - 600, body, secret);
        assert!(!verify(body, Some(&header), secret, DEFAULT_TOLERANCE));
    }

    #[test]
    fn verify_rejects_a_missing_or_malformed_header() {
        assert!(!verify("{}", None, "whsec_test", DEFAULT_TOLERANCE));
        assert!(!verify(
            "{}",
            Some("garbage"),
            "whsec_test",
            DEFAULT_TOLERANCE
        ));
        assert!(!verify(
            "{}",
            Some("t=abc,v1=zz"),
            "whsec_test",
            DEFAULT_TOLERANCE
        ));
    }

    #[test]
    fn verify_rejects_a_wrong_secret() {
        let body = "{}";
        let header = sign(now(), body, "right_secret");
        assert!(!verify(
            body,
            Some(&header),
            "wrong_secret",
            DEFAULT_TOLERANCE
        ));
    }

    #[test]
    fn construct_event_parses_a_valid_delivery() {
        let body = r#"{"id":"evt_1","type":"post.published","createdAt":"2026-01-01T00:00:00Z","data":{"postId":"p_1"}}"#;
        let secret = "whsec_test";
        let header = sign(now(), body, secret);
        let event = construct_event(body, Some(&header), secret, DEFAULT_TOLERANCE).unwrap();
        assert_eq!(event.id, "evt_1");
        assert_eq!(event.event_type, "post.published");
    }

    #[test]
    fn construct_event_errors_on_a_bad_signature() {
        let err = construct_event("{}", Some("t=1,v1=00"), "s", DEFAULT_TOLERANCE).unwrap_err();
        assert!(err.is_auth_error());
    }
}
