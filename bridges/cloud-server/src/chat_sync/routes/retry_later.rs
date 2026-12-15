//! Refusals that ask the client to wait and send the same request again.
use super::*;

pub(super) fn rate_limited_response(retry_after: std::time::Duration) -> Response {
    let mut response = error_response(
        StatusCode::TOO_MANY_REQUESTS,
        "RATE_LIMITED",
        "Too many requests. Try again shortly.",
        None,
    );
    if let Ok(value) = retry_after.as_secs().max(1).to_string().parse() {
        response.headers_mut().insert("Retry-After", value);
    }
    response
}

/// The write lost a deadlock or serialization conflict on every attempt.
/// Nothing was saved, so the same request can be sent again.
pub(super) fn busy_response() -> Response {
    let mut response = error_response(
        StatusCode::SERVICE_UNAVAILABLE,
        "CHAT_BUSY",
        "Kordi is busy right now. Try again in a moment.",
        None,
    );
    response
        .headers_mut()
        .insert("Retry-After", axum::http::HeaderValue::from_static("1"));
    response
}
