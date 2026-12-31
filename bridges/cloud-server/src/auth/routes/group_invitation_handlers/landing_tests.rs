use super::landing::{claim_redirect_target, group_invitation_not_found, landing_response};
use super::landing_view::{landing_document, LandingView, SIGN_IN_RETURN_PARAM};
use super::*;

const TOKEN: &str = "kordi_gi_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

#[test]
fn signed_out_page_names_inviter_group_and_count_and_returns_after_sign_in() {
    let page = landing_document(&LandingView::SignedOut {
        inviter: "Maya <Chen>".to_string(),
        group: "Reading group".to_string(),
        member_count: 3,
        token: TOKEN.to_string(),
        device: Device::Mac,
        web: false,
    });
    assert!(page.contains("Maya &lt;Chen&gt; invited you to Reading group"));
    assert!(!page.contains("<Chen>"));
    assert!(page.contains("3 members on Kordi"));
    assert!(page.contains(&format!(
        r#"href="/register?{SIGN_IN_RETURN_PARAM}=%2Fg%2F{TOKEN}">Sign up</a>"#
    )));
    assert!(page.contains(&format!(
        r#"href="/login?{SIGN_IN_RETURN_PARAM}=%2Fg%2F{TOKEN}">Log in</a>"#
    )));
    assert!(page.contains(&format!(
        "Have Kordi? <a href=\"{}\">Open the app</a>",
        group_invite_deep_link(TOKEN)
    )));
    assert!(!page.contains("No download needed."));
    assert!(!page.contains("groupInvite"));
    assert!(!page.contains("<form"));
    assert!(!page.contains("<script"));
    // The kordi.ai home page's type, header and footer.
    assert!(page.contains("/research-preview/public/assets/fonts/geist-600.ttf"));
    assert!(page.contains(r#"<header class="wrap mast">"#));
    assert!(page.contains(r#"<nav aria-label="Footer">"#));
    assert!(!page.contains("Marcellus"));
    // The card's actions, then the header's, return to this invitation.
    let card = page.find(r#"<section class="x-auth-card">"#).unwrap();
    let card_sign_up = page.find(r#"class="button button-primary""#).unwrap();
    assert!(card < card_sign_up);
    assert!(page.contains(&format!(
        r#"<a class="nav-login" href="/login?{SIGN_IN_RETURN_PARAM}=%2Fg%2F{TOKEN}">Log in</a>"#
    )));
    assert!(page.contains(&format!(
        r#"<a class="nav-signup" href="/register?{SIGN_IN_RETURN_PARAM}=%2Fg%2F{TOKEN}">Sign up</a>"#
    )));
}

fn every_view() -> Vec<LandingView> {
    vec![
        LandingView::SignedOut {
            inviter: "Maya Chen".to_string(),
            group: "Reading group".to_string(),
            member_count: 1,
            token: TOKEN.to_string(),
            device: Device::Other,
            web: true,
        },
        LandingView::SignedIn {
            group: "Reading group".to_string(),
            viewer: None,
            token: TOKEN.to_string(),
            csrf: "csrf-value".to_string(),
            device: Device::Mac,
            web: true,
        },
        LandingView::Member {
            group: "Reading group".to_string(),
            token: TOKEN.to_string(),
            web: false,
        },
        LandingView::Expired,
        LandingView::Invalid,
        LandingView::Full,
        LandingView::TooManyPending {
            token: TOKEN.to_string(),
            web: false,
        },
        LandingView::Retry {
            token: TOKEN.to_string(),
        },
        LandingView::Unavailable,
    ]
}

#[test]
fn every_state_uses_the_sign_in_layout_with_the_home_page_lines() {
    for view in every_view() {
        let page = landing_document(&view);
        assert!(page.contains(r#"<body class="interior-page x-auth-page">"#));
        assert!(page.contains(r#"<main id="main" class="x-story">"#));
        assert!(page.contains(
            r#"<p class="x-story-headline">Build the next <span>supercollaboration.</span></p>"#
        ));
        assert!(page.contains(
            "Grounding, syncing and negotiating better with proactive and cooperative agents."
        ));
        // The invitation sits in the card, after the story copy.
        let copy = page.find(r#"class="x-story-copy""#).unwrap();
        let card = page.find(r#"<section class="x-auth-card">"#).unwrap();
        let heading = page.find("<h1>").unwrap();
        assert!(copy < card && card < heading);
        assert!(page.contains(r#"<div class="x-story-reel" aria-hidden="true" inert>"#));
        assert!(page.contains(r#"<a href="https://github.com/Kordi-AI/Kordi">GitHub</a>"#));
        assert!(!page.contains("<script"));
        // Only signed-out visitors get the header's account links.
        assert_eq!(
            page.contains(r#"class="nav-login""#),
            matches!(view, LandingView::SignedOut { .. })
        );
    }
}

#[test]
fn signed_in_page_claims_only_through_a_form_with_the_csrf_token() {
    let page = landing_document(&LandingView::SignedIn {
        group: "Reading group".to_string(),
        viewer: Some("Ana Silva".to_string()),
        token: TOKEN.to_string(),
        csrf: "csrf-value".to_string(),
        device: Device::Mac,
        web: false,
    });
    assert!(page.contains("Open Kordi to join"));
    assert!(page.contains("Reading group is waiting in the app."));
    assert!(page.contains(&format!(r#"method="post" action="/g/{TOKEN}""#)));
    assert!(page.contains(r#"name="csrf" value="csrf-value""#));
    assert!(page.contains(r#"name="continue" value="app">Open Kordi</button>"#));
    assert!(!page.contains("Continue on the web"));
    assert!(page.contains(&format!(
        r#"Need the app? <a href="{}/download/mac">Download for Mac</a>"#,
        crate::distribution::public_origin()
    )));
    assert!(page.contains(">AS</span><span>Ana Silva</span>"));
    assert!(!page.contains("Sign up"));
    assert!(!page.contains("<script"));
}

#[test]
fn signed_in_page_offers_the_app_and_the_web_from_one_claim_form() {
    let page = landing_document(&LandingView::SignedIn {
        group: "Reading <group>".to_string(),
        viewer: Some("Ana Silva".to_string()),
        token: TOKEN.to_string(),
        csrf: "csrf-value".to_string(),
        device: Device::IPhone,
        web: true,
    });
    assert!(page.contains("<h1>Join Reading &lt;group&gt;</h1>"));
    assert!(page.contains("No download needed."));
    assert_eq!(page.matches("<form").count(), 1);
    assert!(page.contains(&format!(r#"method="post" action="/g/{TOKEN}""#)));
    assert!(page.contains(r#"name="csrf" value="csrf-value""#));
    let open = page
        .find(r#"<button class="button button-secondary" type="submit" name="continue" value="app">Open the app</button>"#)
        .expect("secondary Open the app");
    let web = page
        .find(r#"<button class="button button-primary" type="submit" name="continue" value="web">Continue on the web</button>"#)
        .expect("primary Continue on the web");
    assert!(web < open);
    assert!(page.contains(&format!(
        r#"Need the app? <a href="{IPHONE_BETA_URL}">Get the iPhone beta</a>"#
    )));
    assert!(!page.contains("Download for Mac"));
    assert!(!page.contains("<script"));
}

#[test]
fn claims_continue_only_to_the_web_app_or_the_deep_link() {
    assert_eq!(claim_redirect_target(TOKEN, true), "/app/");
    assert_eq!(
        claim_redirect_target(TOKEN, false),
        group_invite_deep_link(TOKEN)
    );
    assert!(group_invite_deep_link(TOKEN).starts_with(&format!(
        "{}://group-invite/",
        crate::distribution::callback_scheme()
    )));
}

#[test]
fn member_page_opens_the_app() {
    for web in [false, true] {
        let page = landing_document(&LandingView::Member {
            group: "Reading group".to_string(),
            token: TOKEN.to_string(),
            web,
        });
        assert!(page.contains("You&#39;re in Reading group"));
        assert!(page.contains(&format!(
            "href=\"{}\">Open the app</a>",
            group_invite_deep_link(TOKEN)
        )));
        assert_eq!(
            page.contains(r#"class="button button-primary" href="/app/">Continue on the web</a>"#),
            web
        );
        assert!(!page.contains("<form"));
    }
}

#[test]
fn signed_out_page_offers_kordi_for_the_visitors_device() {
    let page = |device| {
        landing_document(&LandingView::SignedOut {
            inviter: "Maya Chen".to_string(),
            group: "Reading group".to_string(),
            member_count: 2,
            token: TOKEN.to_string(),
            device,
            web: true,
        })
    };
    let query = format!("{SIGN_IN_RETURN_PARAM}=%2Fapp%2F%3FgroupInvite%3D{TOKEN}");

    let mac = page(Device::Mac);
    assert!(mac.contains(&format!(
        r#"<p class="quiet on-mouse">New to Kordi? <a href="{}/download/mac">Download for Mac</a></p>"#,
        crate::distribution::public_origin()
    )));
    // iPadOS Safari reports a Mac; on a touch screen it gets the iPhone beta.
    assert!(mac.contains(&format!(
        r#"<p class="quiet on-touch">New to Kordi? <a href="{IPHONE_BETA_URL}">Get the iPhone beta</a></p>"#
    )));

    let iphone = page(Device::IPhone);
    assert!(iphone.contains(&format!(
        r#"<p class="quiet">New to Kordi? <a href="{IPHONE_BETA_URL}">Get the iPhone beta</a></p>"#
    )));
    assert!(!iphone.contains("Download for Mac"));

    let other = page(Device::Other);
    assert!(!other.contains("Download for Mac"));
    assert!(!other.contains(IPHONE_BETA_URL));

    for page in [mac, iphone, other] {
        assert!(page.contains("Use Kordi in your browser. No download needed."));
        for path in ["register", "login"] {
            assert_eq!(
                page.matches(&format!(r#"href="/{path}?{query}""#)).count(),
                2
            );
        }
        assert!(page.contains(&format!(
            "Have Kordi? <a href=\"{}\">Open the app</a>",
            group_invite_deep_link(TOKEN)
        )));
        assert!(!page.contains("/updates/releases/"));
    }
}

#[test]
fn signed_in_page_offers_the_app_only_where_there_is_one() {
    let page = |device, web| {
        landing_document(&LandingView::SignedIn {
            group: "Reading group".to_string(),
            viewer: None,
            token: TOKEN.to_string(),
            csrf: "csrf-value".to_string(),
            device,
            web,
        })
    };
    let open_app = r#"value="app">"#;
    let primary_web = r#"<button class="button button-primary" type="submit" name="continue" value="web">Continue on the web</button>"#;

    let mac = page(Device::Mac, true);
    assert!(mac.contains(open_app));
    assert!(mac.contains("Download for Mac"));
    assert!(mac.contains(primary_web));

    // Windows, Linux and Android have no app: the web is the one way in.
    let other = page(Device::Other, true);
    assert!(other.contains("<h1>Join Reading group</h1>"));
    assert!(other.contains("No download needed."));
    assert!(other.contains(primary_web));
    assert!(!other.contains(open_app));
    assert!(!other.contains("Need the app?"));

    // Without the browser application the app is still the only choice.
    let other = page(Device::Other, false);
    assert!(other.contains("Open Kordi to join"));
    assert!(other.contains(open_app));
    assert!(!other.contains("Continue on the web"));
}

#[test]
fn expired_page_does_not_name_the_inviter_or_group() {
    let page = landing_document(&LandingView::Expired);
    assert!(page.contains("This link expired"));
    assert!(page.contains("Ask the sender for a new one."));
    assert!(!page.contains("invited you"));
    assert!(!page.contains("group-invite/"));
    assert!(!page.contains("<form"));
}

#[test]
fn invalid_and_full_pages_say_why_without_naming_the_group() {
    for (view, title, line) in [
        (
            LandingView::Invalid,
            "This link doesn&#39;t work",
            "It may have been reset. Ask the sender for a new one.",
        ),
        (
            LandingView::Full,
            "This group is full",
            "Ask a group admin to make room.",
        ),
    ] {
        let page = landing_document(&view);
        assert!(page.contains(&format!("<h1>{title}</h1>")), "{title}");
        assert!(page.contains(&format!("<p>{line}</p>")), "{title}");
        assert!(page.contains(&format!(
            r#"<a href="{}/">Go to Kordi</a>"#,
            crate::distribution::public_origin()
        )));
        assert!(!page.contains("invited you"));
        assert!(!page.contains("Reading group"));
        assert!(!page.contains("group-invite/"));
        assert!(!page.contains("<form"));
    }
}

#[tokio::test]
async fn paths_that_are_not_an_invitation_get_the_invalid_link_page() {
    let response = group_invitation_not_found().await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(response.headers().get("cache-control").unwrap(), "no-store");
    let body = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let page = String::from_utf8_lossy(&body);
    assert!(page.contains("<h1>This link doesn&#39;t work</h1>"));
}

#[test]
fn landing_response_allows_the_form_and_the_app_redirect_only() {
    let response = landing_response(StatusCode::OK, &LandingView::Expired);
    let headers = response.headers();
    let csp = headers
        .get("content-security-policy")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(csp.contains("default-src 'none'"));
    assert!(csp.contains(&format!(
        "form-action 'self' {}:;",
        crate::distribution::callback_scheme()
    )));
    assert!(!csp.contains("script-src"));
    assert_eq!(headers.get("referrer-policy").unwrap(), "same-origin");
    assert_eq!(headers.get("cache-control").unwrap(), "no-store");
}
