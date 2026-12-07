//! The `/g/<token>` page a group invitation link opens in a browser.
//!
//! Signed out, it names the inviter and the group and offers sign-up and
//! log-in pages that return here, and Kordi for the visitor's device. Signed
//! in on the web, a form POST claims the invitation for the account and then
//! opens the app or, when it is served on this origin, the browser
//! application, which offers the same join prompt; nothing is claimed when
//! the page loads. Expired, invalid or full links never name the inviter.
//! [`super::landing_view`] renders each state.

use super::landing_view::{landing_document, LandingView, CONTINUE_ON_WEB};
use super::pending::{claim_for_account, inviter_name, is_group_member, ClaimOutcome};
use super::*;

pub(super) fn landing_response(status: StatusCode, view: &LandingView) -> Response {
    // The form posts to this origin and then redirects to the app's scheme,
    // so `form-action` allows both. `same-origin` keeps the `Origin` header
    // on that POST, which the CSRF check requires.
    let csp = format!(
        "default-src 'none'; style-src 'unsafe-inline'; font-src 'self'; img-src 'self'; \
         base-uri 'none'; form-action 'self' {}:; frame-ancestors 'none'",
        crate::distribution::callback_scheme()
    );
    let mut response = (status, Html(landing_document(view))).into_response();
    let headers = response.headers_mut();
    for (name, value) in [
        ("cache-control", "no-store".to_string()),
        ("content-security-policy", csp),
        ("referrer-policy", "same-origin".to_string()),
        ("x-content-type-options", "nosniff".to_string()),
        ("x-frame-options", "DENY".to_string()),
    ] {
        if let Ok(value) = value.parse() {
            headers.insert(name, value);
        }
    }
    response
}

async fn viewer_name(pool: &PgPool, account_id: &str) -> Option<String> {
    let row: Option<(Option<String>,)> =
        query_as("SELECT display_name FROM cloud_accounts WHERE account_id = $1")
            .bind(account_id)
            .fetch_optional(pool)
            .await
            .ok()?;
    row?.0
        .map(|name| name.trim().chars().take(80).collect::<String>())
        .filter(|name| !name.is_empty())
}

/// `GET /g/:token`
pub(crate) async fn group_invitation_landing(
    State(state): State<Arc<ServerState>>,
    Extension(rate_limiter): Extension<Arc<CloudRateLimiter>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    headers: HeaderMap,
    axum::extract::Path(token): axum::extract::Path<String>,
) -> Response {
    if let RateLimitDecision::Limited { retry_after } = rate_limiter
        .observe_address_limit(
            INVITATION_VIEW_ADDRESS_LIMIT,
            client_ip(&headers, connect_info.as_ref()),
        )
        .await
    {
        return limited_response(retry_after);
    }
    let pool = state.db_pool();
    let record = match lookup_group_invitation(pool, &token).await {
        Ok(GroupInvitationLookup::Valid(record)) => {
            match refresh_group_invitation_record(pool, *record).await {
                Ok(Some(record)) => record,
                Ok(None) => return landing_response(StatusCode::NOT_FOUND, &LandingView::Invalid),
                Err(_) => {
                    return landing_response(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        &LandingView::Unavailable,
                    )
                }
            }
        }
        Ok(GroupInvitationLookup::Invalid) => {
            return landing_response(StatusCode::NOT_FOUND, &LandingView::Invalid)
        }
        Ok(GroupInvitationLookup::Expired) => {
            return landing_response(StatusCode::GONE, &LandingView::Expired)
        }
        Err(_) => {
            return landing_response(StatusCode::INTERNAL_SERVER_ERROR, &LandingView::Unavailable)
        }
    };
    let group = record.snapshot.group_title.clone();
    let device = Device::from_headers(&headers);
    let session = signed_in_web_session(&state, &headers).await;
    let web = session.is_some() && configured_browser_app_url().await.is_some();
    let view = match session {
        Some((session, _)) if is_group_member(&record, &session.account_id) => {
            LandingView::Member { group, token, web }
        }
        _ if !group_invitation_has_capacity(&record.snapshot) => {
            return landing_response(StatusCode::CONFLICT, &LandingView::Full)
        }
        Some((session, csrf)) => LandingView::SignedIn {
            group,
            viewer: viewer_name(pool, &session.account_id).await,
            token,
            csrf,
            device,
            web,
        },
        None => LandingView::SignedOut {
            inviter: inviter_name(&record),
            group,
            member_count: record.snapshot.participants.len(),
            token,
            device,
        },
    };
    landing_response(StatusCode::OK, &view)
}

/// `GET /g/` and `GET /g/<token>/<more>`: no invitation link looks like
/// these, so they get the page of any other link that does not work.
pub(crate) async fn group_invitation_not_found() -> Response {
    landing_response(StatusCode::NOT_FOUND, &LandingView::Invalid)
}

#[derive(Debug, Deserialize)]
pub(crate) struct ClaimForm {
    csrf: String,
    #[serde(default, rename = "continue")]
    destination: Option<String>,
}

impl ClaimForm {
    fn continues_on_web(&self) -> bool {
        self.destination.as_deref() == Some(CONTINUE_ON_WEB)
    }
}

/// Where a successful claim continues: the browser application's fixed path
/// or the app's deep link for this token, never a location from the request.
pub(super) fn claim_redirect_target(token: &str, on_web: bool) -> String {
    if on_web {
        BROWSER_APP_PATH.to_string()
    } else {
        group_invite_deep_link(token)
    }
}

/// `POST /g/:token`: the signed-in page's form. Claims the invitation for
/// the web session's account, then opens the app or the browser application.
pub(crate) async fn claim_group_invitation_from_page(
    State(state): State<Arc<ServerState>>,
    Extension(rate_limiter): Extension<Arc<CloudRateLimiter>>,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    headers: HeaderMap,
    axum::extract::Path(token): axum::extract::Path<String>,
    axum::Form(form): axum::Form<ClaimForm>,
) -> Response {
    if let RateLimitDecision::Limited { retry_after } = rate_limiter
        .observe_address_limit(
            INVITATION_PAGE_CLAIM_ADDRESS_LIMIT,
            client_ip(&headers, connect_info.as_ref()),
        )
        .await
    {
        return limited_response(retry_after);
    }
    let Ok(session) = form_web_session(&state, &headers, &form.csrf).await else {
        let token = token
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        return landing_response(StatusCode::FORBIDDEN, &LandingView::Retry { token });
    };
    let on_web = form.continues_on_web();
    match claim_for_account(state.db_pool(), &token, &session.account_id).await {
        Ok(ClaimOutcome::Claimed(_) | ClaimOutcome::AlreadyMember { .. }) => {
            super::super::app_sign_in_handlers::no_store(
                Redirect::to(&claim_redirect_target(&token, on_web)).into_response(),
            )
        }
        // The link stopped working after the page was shown; say why.
        Ok(ClaimOutcome::Unavailable) => {
            match lookup_group_invitation(state.db_pool(), &token).await {
                Ok(GroupInvitationLookup::Expired) => {
                    landing_response(StatusCode::GONE, &LandingView::Expired)
                }
                _ => landing_response(StatusCode::NOT_FOUND, &LandingView::Invalid),
            }
        }
        Ok(ClaimOutcome::GroupFull) => landing_response(StatusCode::CONFLICT, &LandingView::Full),
        Ok(ClaimOutcome::TooManyPending) => landing_response(
            StatusCode::TOO_MANY_REQUESTS,
            &LandingView::TooManyPending {
                token,
                web: configured_browser_app_url().await.is_some(),
            },
        ),
        Err(_) => landing_response(StatusCode::INTERNAL_SERVER_ERROR, &LandingView::Unavailable),
    }
}
