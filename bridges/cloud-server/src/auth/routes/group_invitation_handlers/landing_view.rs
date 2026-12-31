//! Each state of the `/g/<token>` page, as a card inside the kordi.ai sign-in
//! layout ([`super::landing_page`]).

use super::*;

const USERS_ICON: &str = r#"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/></svg>"#;
const LINK_ICON: &str = r#"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 17H7A5 5 0 0 1 7 7h2"/><path d="M15 7h2a5 5 0 1 1 0 10h-2"/><path d="M8 12h8"/></svg>"#;

/// The sign-in pages read the path to return to from this query parameter.
pub(super) const SIGN_IN_RETURN_PARAM: &str = "next";

/// The form field that names where the signed-in page continues after the
/// claim. Only [`CONTINUE_ON_WEB`] picks the browser application; any other
/// value opens the app.
pub(super) const CONTINUE_FIELD: &str = "continue";
pub(super) const CONTINUE_ON_WEB: &str = "web";

pub(super) enum LandingView {
    SignedOut {
        inviter: String,
        group: String,
        member_count: usize,
        token: String,
        device: Device,
        web: bool,
    },
    SignedIn {
        group: String,
        viewer: Option<String>,
        token: String,
        csrf: String,
        device: Device,
        web: bool,
    },
    Member {
        group: String,
        token: String,
        web: bool,
    },
    Expired,
    /// Never issued, reset, or its group or inviter changed.
    Invalid,
    Full,
    TooManyPending {
        token: String,
        web: bool,
    },
    Retry {
        token: String,
    },
    Unavailable,
}

fn member_line(count: usize) -> String {
    if count == 1 {
        "1 member on Kordi".to_string()
    } else {
        format!("{count} members on Kordi")
    }
}

fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

fn link(class: &str, href: &str, label: &str) -> String {
    format!(
        r#"<a class="{class}" href="{}">{}</a>"#,
        escape_html(href),
        escape_html(label)
    )
}

/// Members and people at the pending limit have nothing left to claim.
fn open_app_actions(token: &str, web: bool) -> String {
    let native = group_invite_deep_link(token);
    let buttons = if web {
        format!(
            "{}{}",
            link(
                "button button-primary",
                BROWSER_APP_PATH,
                "Continue on the web"
            ),
            link("button button-secondary", &native, "Open the app"),
        )
    } else {
        link("button button-primary", &native, "Open the app")
    };
    format!(r#"<div class="actions">{buttons}</div>"#)
}

fn quiet(class: &str, lead: &str, href: &str, label: &str) -> String {
    format!(
        r#"<p class="quiet{class}">{} <a href="{}">{}</a></p>"#,
        escape_html(lead),
        escape_html(href),
        escape_html(label)
    )
}

/// Quiet lines under the actions, one per [`quiet`] link; hidden ones leave
/// no gap.
fn quiet_lines(lines: &str) -> String {
    if lines.is_empty() {
        return String::new();
    }
    format!(r#"<div class="quiet-lines">{lines}</div>"#)
}

fn open_app_quiet(token: &str) -> String {
    quiet(
        "",
        "Have Kordi?",
        &group_invite_deep_link(token),
        "Open the app",
    )
}

/// The app for `device` after `lead`: the Mac download, with the iPhone beta
/// for an iPad that reports a Mac, or the iPhone beta. Other devices have no
/// app.
fn get_app_quiet(lead: &str, device: Device) -> String {
    let iphone = |class| quiet(class, lead, IPHONE_BETA_URL, "Get the iPhone beta");
    match device {
        Device::Mac => format!(
            "{}{}",
            quiet(" on-mouse", lead, &mac_download_url(), "Download for Mac"),
            iphone(" on-touch")
        ),
        Device::IPhone => iphone(""),
        Device::Other => String::new(),
    }
}

/// Take the invitation to the browser app's Join prompt after authentication.
/// On a native-only installation, return here for the app hand-off.
fn sign_in_query(token: &str, web: bool) -> String {
    let next = if web {
        format!("{BROWSER_APP_PATH}?groupInvite={token}")
    } else {
        format!("/g/{token}")
    };
    url::form_urlencoded::Serializer::new(String::new())
        .append_pair(SIGN_IN_RETURN_PARAM, &next)
        .finish()
}

/// The page's body: icon, heading, line and actions for one state.
pub(super) fn landing_content(view: &LandingView) -> (String, String) {
    let card = |icon: &str, title: &str, line: Option<&str>, rest: &str| {
        let line = line
            .map(|line| format!("<p>{}</p>", escape_html(line)))
            .unwrap_or_default();
        format!(
            r#"<span class="tile">{icon}</span>
        <h1>{}</h1>
        {line}
        {rest}"#,
            escape_html(title)
        )
    };
    // A link that no longer leads to a group: no inviter and no group.
    let notice = |icon: &str, title: &str, line: &str| {
        let home = format!(
            r#"<p class="quiet"><a href="{}">Go to Kordi</a></p>"#,
            escape_html(&homepage_url())
        );
        (title.to_string(), card(icon, title, Some(line), &home))
    };
    match view {
        LandingView::SignedOut {
            inviter,
            group,
            member_count,
            token,
            device,
            web,
        } => {
            let title = format!("{inviter} invited you to {group}");
            let query = sign_in_query(token, *web);
            let hint = if *web {
                r#"<p class="web-hint">Use Kordi in your browser. No download needed.</p>"#
            } else {
                ""
            };
            let get_kordi = get_app_quiet("New to Kordi?", *device);
            let actions = format!(
                r#"<div class="actions">{hint}{}{}</div>
        {}"#,
                link(
                    "button button-primary",
                    &format!("/register?{query}"),
                    "Sign up"
                ),
                link(
                    "button button-secondary",
                    &format!("/login?{query}"),
                    "Log in"
                ),
                quiet_lines(&format!("{get_kordi}{}", open_app_quiet(token))),
            );
            let line = member_line(*member_count);
            (
                title.clone(),
                card(USERS_ICON, &title, Some(&line), &actions),
            )
        }
        LandingView::SignedIn {
            group,
            viewer,
            token,
            csrf,
            device,
            web,
        } => {
            let who = viewer
                .as_deref()
                .map(|name| {
                    format!(
                        r#"<span class="who"><span>{}</span><span>{}</span></span>"#,
                        escape_html(&initials(name)),
                        escape_html(name)
                    )
                })
                .unwrap_or_default();
            // Both buttons submit the same claim; the button's value picks
            // where to continue afterwards.
            let button = |class: &str, value: &str, label: &str| {
                format!(
                    r#"<button class="button {class}" type="submit" name="{CONTINUE_FIELD}" value="{value}">{label}</button>"#
                )
            };
            let (buttons, line) = if *web {
                let mut buttons = button("button-primary", CONTINUE_ON_WEB, "Continue on the web");
                if *device != Device::Other {
                    buttons.push_str(&button("button-secondary", "app", "Open the app"));
                }
                (buttons, "No download needed.".to_string())
            } else {
                (
                    button("button-primary", "app", "Open Kordi"),
                    format!("{group} is waiting in the app."),
                )
            };
            let rest = format!(
                r#"{who}
        <form class="actions" method="post" action="/g/{}">
          <input type="hidden" name="csrf" value="{}">
          {buttons}
        </form>
        {}"#,
                escape_html(token),
                escape_html(csrf),
                quiet_lines(&get_app_quiet("Need the app?", *device)),
            );
            let title = format!("Join {group}");
            let heading = if *web {
                title.as_str()
            } else {
                "Open Kordi to join"
            };
            (title.clone(), card(USERS_ICON, heading, Some(&line), &rest))
        }
        LandingView::Member { group, token, web } => {
            let title = format!("You're in {group}");
            let actions = open_app_actions(token, *web);
            (title.clone(), card(USERS_ICON, &title, None, &actions))
        }
        LandingView::Expired => notice(
            LINK_ICON,
            "This link expired",
            "Ask the sender for a new one.",
        ),
        LandingView::Invalid => notice(
            LINK_ICON,
            "This link doesn't work",
            "It may have been reset. Ask the sender for a new one.",
        ),
        LandingView::Full => notice(
            USERS_ICON,
            "This group is full",
            "Ask a group admin to make room.",
        ),
        LandingView::TooManyPending { token, web } => (
            "Too many invitations".to_string(),
            card(
                USERS_ICON,
                "Too many invitations waiting",
                Some("Join or dismiss one in Kordi first."),
                &open_app_actions(token, *web),
            ),
        ),
        LandingView::Retry { token } => (
            "Try again".to_string(),
            card(
                LINK_ICON,
                "Try again",
                Some("Reload this page and try again."),
                &format!(
                    r#"<div class="actions">{}</div>"#,
                    link("button button-primary", &format!("/g/{token}"), "Reload")
                ),
            ),
        ),
        LandingView::Unavailable => (
            "Something went wrong".to_string(),
            card(
                LINK_ICON,
                "Something went wrong",
                Some("Try again shortly."),
                "",
            ),
        ),
    }
}

pub(super) fn landing_document(view: &LandingView) -> String {
    let (title, content) = landing_content(view);
    let query = match view {
        LandingView::SignedOut { token, web, .. } => Some(sign_in_query(token, *web)),
        _ => None,
    };
    super::landing_page::page_shell(&title, &content, query.as_deref())
}
