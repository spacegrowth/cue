//! Codex and Pi retrying a request, or out of usage (#2050), read off their own lines so a session says it as a
//! Claude session does: the retry's short line ("No connection · try 2 of 5"), a usage limit as the API error it is.

use crate::logs::usage::Retry;
use serde_json::Value;

/// Codex's `error` notification when it will try again (`willRetry`): its message ("Reconnecting... 2/5", or
/// "Reconnecting... waiting for network") and what failed (`codexErrorInfo`: "serverOverloaded", or
/// `{"responseStreamDisconnected": {"httpStatusCode": null}}`). None when it won't retry: its turn's end says why.
pub fn codex_retry(p: &Value) -> Option<Retry> {
    if p.get("willRetry").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let error = p.get("error").unwrap_or(&Value::Null);
    let message = error.get("message").and_then(Value::as_str).unwrap_or_default();
    let info = error.get("codexErrorInfo").unwrap_or(&Value::Null);
    let (kind, status) = match info {
        Value::String(s) => (s.clone(), None),
        Value::Object(m) => m.iter().next().map(|(k, v)| (k.clone(), v.get("httpStatusCode").and_then(Value::as_u64))).unwrap_or_default(),
        _ => (String::new(), None),
    };
    let connection = matches!(kind.as_str(), "httpConnectionFailed" | "responseStreamConnectionFailed" | "responseStreamDisconnected");
    let network = message.contains("waiting for network") || (connection && status.is_none());
    let (attempt, max) = tries(message.rsplit(' ').next().unwrap_or_default());
    Some(Retry::new(kind, attempt, max, 0, network, status.unwrap_or(0)).by("Codex"))
}

/// A failed Codex turn's error (`turn.error`) that is its plan's usage limit.
pub fn codex_out_of_usage(error: &Value) -> bool {
    error.get("codexErrorInfo").and_then(Value::as_str) == Some("usageLimitExceeded")
}

/// Pi's `auto_retry_start`: which try of how many, and its provider's error ("529 overloaded", "fetch failed").
pub fn pi_retry(v: &Value) -> Retry {
    let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    let message = v.get("errorMessage").and_then(Value::as_str).unwrap_or_default();
    let status = message.split_whitespace().next().and_then(|w| w.parse::<u64>().ok()).filter(|s| (100..600).contains(s)).unwrap_or(0);
    let m = message.to_ascii_lowercase();
    let network = status == 0 && ["fetch failed", "econn", "enotfound", "network", "socket", "connection", "timed out"].iter().any(|w| m.contains(w));
    Retry::new(message.to_string(), n("attempt"), n("maxAttempts"), crate::model::now_ms() + n("delayMs"), network, status).by("Pi")
}

/// A Pi reply's error that is its provider's usage limit, not one it retries ("You have hit your ChatGPT usage limit").
pub fn pi_out_of_usage(message: &str) -> bool {
    let m = message.to_lowercase();
    m.contains("usage limit") || m.contains("out of usage") || m.contains("quota")
}

/// "2/5" → (2, 5); anything else (0, 0).
fn tries(word: &str) -> (u64, u64) {
    let mut parts = word.split('/').map(|p| p.parse::<u64>().ok());
    match (parts.next().flatten(), parts.next().flatten(), parts.next()) {
        (Some(a), Some(m), None) => (a, m),
        _ => (0, 0),
    }
}
