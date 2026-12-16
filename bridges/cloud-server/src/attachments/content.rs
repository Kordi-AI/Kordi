use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::Response;
use axum::Extension;

use super::access::attachment_access_row;
use super::response::err;
use super::{presign_download_url, routes::s3_or_503};
use crate::auth::routes::CloudSession;
use crate::server::ServerState;

/// Streams attachment bytes through the authenticated Cloud API while keeping
/// object storage private and preserving HTTP range requests for media. The
/// bytes are never rendered as a page.
pub async fn content(
    State(state): State<Arc<ServerState>>,
    Extension(session): Extension<CloudSession>,
    Path(attachment_id): Path<String>,
    request_headers: HeaderMap,
) -> Response {
    stream_attachment_content(&state, &session, &attachment_id, &request_headers).await
}

pub(super) async fn stream_attachment_content(
    state: &ServerState,
    session: &CloudSession,
    attachment_id: &str,
    request_headers: &HeaderMap,
) -> Response {
    let s3 = match s3_or_503(state) {
        Ok(value) => value,
        Err(resp) => return *resp,
    };

    let (object_key, _, _, content_type, detected_content_type, size_bytes, _) =
        match attachment_access_row(state, session, attachment_id).await {
            Ok(value) => value,
            Err(resp) => return *resp,
        };
    let object = StoredObject {
        object_key: &object_key,
        content_type: content_type.as_deref(),
        detected_content_type: detected_content_type.as_deref(),
        size_bytes,
    };
    stream_object(s3, &object, request_headers).await
}

/// The stored facts of a finalized attachment that streaming its bytes needs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StoredObject<'a> {
    pub object_key: &'a str,
    pub content_type: Option<&'a str>,
    pub detected_content_type: Option<&'a str>,
    pub size_bytes: Option<i64>,
}

/// Streams a finalized attachment that the caller already checked the
/// reader may see by another rule than [`attachment_access_row`] (a Grounding
/// room gallery item), with the same headers and range handling as
/// `/content`. The bytes are never rendered as a page.
pub(crate) async fn stream_readable_object(
    state: &ServerState,
    object: &StoredObject<'_>,
    request_headers: &HeaderMap,
) -> Response {
    match s3_or_503(state) {
        Ok(s3) => stream_object(s3, object, request_headers).await,
        Err(resp) => *resp,
    }
}

async fn stream_object(
    s3: &crate::attachments::S3Config,
    object: &StoredObject<'_>,
    request_headers: &HeaderMap,
) -> Response {
    let StoredObject {
        object_key,
        content_type,
        detected_content_type,
        size_bytes,
    } = *object;
    let url = match presign_download_url(s3, object_key) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("[attachments] presign content download: {error}");
            return err(
                "server_error",
                "Could not sign download URL.",
                StatusCode::INTERNAL_SERVER_ERROR,
            );
        }
    };

    let mut object_request = reqwest::Client::new().get(url.to_string());
    if let Some(value) = request_headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
    {
        object_request = object_request.header(reqwest::header::RANGE, value);
    }
    let object_response = match object_request.send().await {
        Ok(resp)
            if resp.status().is_success()
                || resp.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE =>
        {
            resp
        }
        Ok(resp) => {
            eprintln!("[attachments] content fetch failed: {}", resp.status());
            return err(
                "server_error",
                "Could not download attachment.",
                StatusCode::BAD_GATEWAY,
            );
        }
        Err(error) => {
            eprintln!("[attachments] content fetch request failed: {error}");
            return err(
                "server_error",
                "Could not download attachment.",
                StatusCode::BAD_GATEWAY,
            );
        }
    };

    let object_content_type = object_response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let object_content_length = object_response.content_length();
    let object_status = object_response.status();

    let mut headers = HeaderMap::new();
    if let Some(value) = detected_content_type
        .or(object_content_type.as_deref())
        .or(content_type)
    {
        if let Ok(header_value) = HeaderValue::from_str(value) {
            headers.insert(header::CONTENT_TYPE, header_value);
        }
    }
    let length = response_length(object_status, object_content_length, size_bytes);
    if let Some(length) = length {
        if let Ok(header_value) = HeaderValue::from_str(&length.to_string()) {
            headers.insert(header::CONTENT_LENGTH, header_value);
        }
    }
    for name in [header::ACCEPT_RANGES, header::CONTENT_RANGE] {
        if let Some(value) = object_response.headers().get(name.as_str()) {
            if let Ok(value) = HeaderValue::from_bytes(value.as_bytes()) {
                headers.insert(name, value);
            }
        }
    }
    let mut response = Response::new(Body::from_stream(object_response.bytes_stream()));
    *response.status_mut() =
        StatusCode::from_u16(object_status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    *response.headers_mut() = headers;
    never_render(response)
}

// Only a full response can inherit the stored object's length. A chunked
// range or error body can be much shorter, so let the transport frame it.
fn response_length(
    status: reqwest::StatusCode,
    body_length: Option<u64>,
    object_size: Option<i64>,
) -> Option<u64> {
    match (status, body_length) {
        (reqwest::StatusCode::OK, None) => object_size.and_then(|size| u64::try_from(size).ok()),
        _ => body_length,
    }
}

/// Adds the headers that stop a browser from running stored bytes as a page
/// in the app's origin; status, body and content type stay as they are.
pub(crate) fn never_render(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("sandbox; default-src 'none'"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment"),
    );
    response
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    use super::{never_render, response_length};

    #[test]
    fn only_full_object_responses_fall_back_to_the_stored_length() {
        use reqwest::StatusCode as Upstream;
        assert_eq!(response_length(Upstream::OK, None, Some(900)), Some(900));
        assert_eq!(response_length(Upstream::OK, None, Some(-1)), None);
        for status in [Upstream::PARTIAL_CONTENT, Upstream::RANGE_NOT_SATISFIABLE] {
            assert_eq!(response_length(status, None, Some(900)), None);
            assert_eq!(response_length(status, Some(2), Some(900)), Some(2));
        }
    }

    #[test]
    fn content_answers_are_never_rendered_as_a_page() {
        let partial = (
            StatusCode::PARTIAL_CONTENT,
            [("content-type", "text/html")],
            "<script>",
        )
            .into_response();
        let response = never_render(partial);
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        let headers = response.headers();
        assert_eq!(headers["content-type"], "text/html");
        assert_eq!(
            headers["content-security-policy"],
            "sandbox; default-src 'none'"
        );
        assert_eq!(headers["x-content-type-options"], "nosniff");
        assert_eq!(headers["content-disposition"], "attachment");
    }
}
