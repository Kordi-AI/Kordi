use super::*;

const MAC_DOWNLOAD_URL: &str = "https://kordi.ai/download/mac";

#[test]
fn app_invite_tokens_are_opaque_and_hash_stably() {
    let first = new_app_invite_token();
    let second = new_app_invite_token();
    assert!(first.starts_with(APP_INVITE_TOKEN_PREFIX));
    assert_ne!(first, second);
    assert_eq!(hash_app_invite_token(&first), hash_app_invite_token(&first));
    assert_ne!(
        hash_app_invite_token(&first),
        hash_app_invite_token(&second)
    );
    assert!(!hash_app_invite_token(&first).contains(&first));
}

#[test]
fn invitation_landing_escapes_inviter_names() {
    assert_eq!(
        escape_html("<Alex & 'friends'>"),
        "&lt;Alex &amp; &#39;friends&#39;&gt;"
    );
}

#[test]
fn each_device_is_offered_only_the_kordi_it_can_install() {
    let page = |device| invitation_landing_document("Join Kordi", "Preview", device);

    let mac = page(Device::Mac);
    assert!(mac.contains(&format!(
        r#"<a class="button button-primary on-mouse" href="{MAC_DOWNLOAD_URL}">"#
    )));
    // iPadOS Safari reports a Mac; on a touch screen the iPhone beta shows instead.
    assert!(mac.contains(&format!(
        r#"<a class="button button-primary on-touch" href="{IPHONE_BETA_URL}">"#
    )));
    assert!(mac.contains("@media (pointer: coarse) { .on-mouse { display: none !important; } }"));

    let iphone = page(Device::IPhone);
    assert!(iphone.contains(&format!(
        r#"<a class="button button-primary" href="{IPHONE_BETA_URL}">"#
    )));
    assert!(iphone.contains("Get Kordi for iPhone"));
    assert!(!iphone.contains(MAC_DOWNLOAD_URL));

    let other = page(Device::Other);
    assert!(!other.contains(MAC_DOWNLOAD_URL));
    assert!(!other.contains(IPHONE_BETA_URL));
    assert!(other.contains(r#"class="button button-primary" href="https://kordi.ai/">Learn more"#));

    for document in [mac, iphone, other] {
        assert!(!document.contains("/updates/releases/"));
    }
}

#[test]
fn invitation_document_matches_the_approved_kordi_surface() {
    let document = invitation_landing_document(
        "Alex Morgan invited you to Kordi.",
        "A shared workspace where people and agents work together.",
        Device::Mac,
    );

    assert!(document.contains("<span>kordi</span>"));
    assert!(document.contains(
        "<link rel=\"icon\" type=\"image/png\" sizes=\"512x512\" href=\"/assets/favicon.png\">"
    ));
    assert!(document.contains("Download Kordi for Mac"));
    assert!(document.contains(MAC_DOWNLOAD_URL));
    assert!(document.contains("href=\"https://kordi.ai/\">Learn more</a>"));
    assert!(document.contains(r#"<nav aria-label="Footer">"#));
    assert!(document.contains(r#"href="https://kordi.ai/terms">Terms</a>"#));
    assert!(document.contains("/research-preview/public/assets/fonts/geist-400.ttf"));
    assert!(!document.contains("Marcellus"));
    assert!(!document.contains("Back to overview"));
    assert!(!document.contains("Kordi beta"));
    assert!(!document.contains("@218208141"));
    assert!(!document.contains("/updates/releases/latest/Kordi.dmg"));
}

#[test]
fn invitation_document_escapes_copy_and_offers_no_download_to_other_devices() {
    let document = invitation_landing_document(
        "<script>alert(1)</script>",
        "Try <again> & ask the sender.",
        Device::Other,
    );

    assert!(document.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(document.contains("Try &lt;again&gt; &amp; ask the sender."));
    assert!(!document.contains("<script>alert(1)</script>"));
    assert!(!document.contains("Download Kordi for Mac"));
    assert!(
        document.contains("class=\"button button-primary\" href=\"https://kordi.ai/\">Learn more")
    );
}

#[test]
fn invitation_document_can_offer_a_safe_open_app_action() {
    let document = invitation_landing_document_with_open_action(
        "Join Product Team",
        "Preview and confirm inside Kordi.",
        Some(("Open Kordi", "kordi://group-invite/kordi_gi_token")),
        Device::Mac,
    );

    assert!(document.contains("Open Kordi"));
    assert!(document.contains("kordi://group-invite/kordi_gi_token"));
    assert!(document.contains("Download Kordi for Mac"));
}

#[test]
fn app_invitation_can_continue_on_the_web_beside_the_download() {
    let document = invitation_landing_document_with_actions(
        "Alex <Morgan> invited you to Kordi.",
        "Join @alex in a shared workspace.",
        None,
        Some(BROWSER_APP_PATH),
        Device::Mac,
    );
    assert!(document
        .contains(r#"<a class="button button-primary" href="/app/">Continue on the web</a>"#));
    assert!(document.contains(&format!(
        r#"<a class="button button-secondary on-mouse" href="{MAC_DOWNLOAD_URL}">"#
    )));
    assert!(
        document.contains(r#"class="button button-secondary" href="https://kordi.ai/">Learn more"#)
    );
    assert!(document.contains("Alex &lt;Morgan&gt; invited you to Kordi."));
    assert!(!document.contains("<script"));
    assert!(!document.contains("<form"));
    assert!(!document.contains("kordi://"));
    assert!(!invitation_landing_document_with_open_action(
        "Join Kordi",
        "Preview",
        None,
        Device::Mac
    )
    .contains("Continue on the web"));
    let response = invitation_landing_html_with_browser_action(
        StatusCode::OK,
        "Join Kordi",
        "Preview",
        None,
        Some(BROWSER_APP_PATH),
        Device::Other,
    );
    assert_eq!(response.headers().get("cache-control").unwrap(), "no-store");
    assert_eq!(
        response.headers().get("referrer-policy").unwrap(),
        "no-referrer"
    );
    assert!(response
        .headers()
        .get("content-security-policy")
        .unwrap()
        .to_str()
        .unwrap()
        .contains("frame-ancestors 'none'"));
}

#[test]
fn invitation_response_allows_the_same_origin_favicon() {
    let response = invitation_landing_html(
        StatusCode::OK,
        "Join Kordi",
        "Continue in the Kordi app.",
        Device::Other,
    );
    let policy = response
        .headers()
        .get("content-security-policy")
        .expect("invitation response should set a content security policy")
        .to_str()
        .expect("content security policy should be valid header text");

    assert!(policy.contains("img-src 'self'"));
}
