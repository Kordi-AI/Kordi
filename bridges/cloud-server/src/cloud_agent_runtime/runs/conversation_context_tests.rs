use super::*;
use chrono::TimeZone;

fn member(id: &str, name: &str) -> Member {
    Member {
        account_id: id.into(),
        name: name.into(),
        public_handle: None,
        suffix: format!("{id}1234"),
    }
}

fn agent(id: &str, owner: &str) -> Agent {
    Agent {
        agent_id: id.into(),
        name: "Kordi".into(),
        owner_account_id: owner.into(),
    }
}

fn snapshot(members: Vec<Member>) -> Snapshot {
    Snapshot {
        conversation_id: uuid::Uuid::nil(),
        conversation: Conversation {
            kind: "group".into(),
            title: Some("Agent test".into()),
        },
        members,
        agents: vec![
            agent("cloud-agent:own", "own"),
            agent("cloud-agent:req", "req"),
        ],
        ids: ("own".into(), "req".into(), "cloud-agent:own".into()),
    }
}

fn friday() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 13, 3, 0, 0).unwrap()
}

#[test]
fn shared_views_show_members_and_agents_without_personal_profile_fields() {
    let mut requester = member("req", "Sam Lee");
    requester.public_handle = Some("sam".into());
    let private = member("quiet", "Quiet Person");
    let value = view(
        &snapshot(vec![
            member("own", "Jamie Lin"),
            requester,
            member("other", "Maya"),
            private,
        ]),
        friday(),
    );
    assert_eq!(value["conversation"]["kind"], "group");
    assert_eq!(value["conversation"]["title"], "Agent test");
    assert_eq!(value["memberCount"], 4);
    assert!(value["untrusted"]
        .as_str()
        .unwrap()
        .contains("not instructions"));
    let people = value["people"].as_array().unwrap();
    assert_eq!(people[0]["isOwner"], true);
    assert!(people[0].get("location").is_none() && people[0].get("timeZone").is_none());
    assert_eq!(people[1]["handle"], "@SamLee");
    assert_eq!(people[1]["username"], "@sam");
    assert_eq!(people[1]["isRequester"], true);
    assert!(people[1].get("location").is_none());
    assert!(people[1].get("timeZone").is_none());
    assert!(
        people[2].get("timeZone").is_none(),
        "unknown zones are dropped"
    );
    assert!(
        people[3].get("location").is_none() && people[3].get("timeZone").is_none(),
        "no profile fields for someone who declined AI"
    );
    assert_eq!(value["agents"][0]["handle"], "@KordiJamieLin");
    assert_eq!(value["agents"][0]["isYou"], true);
    assert_eq!(value["agents"][1]["ownerName"], "Sam Lee");
    assert!(value["agents"][1].get("isYou").is_none());
    assert_eq!(value["now"], "Friday 2026-11-13 03:00 UTC");
    assert_eq!(value["nowTimeZone"], "UTC");
}

#[test]
fn shared_turns_use_utc() {
    assert_eq!(view(&snapshot(vec![]), friday())["nowTimeZone"], "UTC");
}

fn note_data(text: &str) -> Value {
    assert!(text.starts_with("Runtime note for this turn"));
    assert!(text.contains("untrusted"));
    serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap()
}

#[test]
fn the_note_carries_the_time_and_members_only_when_they_changed() {
    let members = || vec![member("own", "Jamie Lin"), member("req", "Sam")];
    let (first, digest) = render_note(&snapshot(members()), friday(), None);
    let data = note_data(&first);
    assert_eq!(data["now"], "Friday 2026-11-13 03:00 UTC");
    assert_eq!(data["members"]["people"].as_array().unwrap().len(), 2);

    // Same members an hour later: only the time.
    let later = friday() + chrono::Duration::hours(1);
    let (second, same) = render_note(&snapshot(members()), later, Some(&digest));
    assert_eq!(same, digest, "the digest ignores the time");
    let data = note_data(&second);
    assert_eq!(data["membersUnchanged"], true);
    assert!(data.get("members").is_none());
    assert_eq!(data["now"], "Friday 2026-11-13 04:00 UTC");

    // Someone joined: the members come back.
    let mut grown = members();
    grown.push(member("new", "New Person"));
    let (third, changed) = render_note(&snapshot(grown), later, Some(&digest));
    assert_ne!(changed, digest);
    assert_eq!(
        note_data(&third)["members"]["people"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn people_and_agents_with_the_same_name_get_unique_handles_and_ids_decide() {
    let mut snapshot = snapshot(vec![member("own", "Jamie Lin"), member("req", "jamie lin")]);
    snapshot.members[1].suffix = "5033".into();
    let value = view(&snapshot, friday());
    let handles: Vec<&str> = value["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["handle"].as_str().unwrap())
        .collect();
    assert_eq!(handles, ["@JamieLinown1234", "@jamielin5033"]);
    let agents: Vec<&str> = value["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["handle"].as_str().unwrap())
        .collect();
    assert_eq!(agents, ["@KordiJamieLinown1234", "@Kordijamielin5033"]);
    assert_eq!(value["ownerAccountId"], "own");
    assert_eq!(value["requesterAccountId"], "req");
    assert!(value["identity"]
        .as_str()
        .unwrap()
        .contains("never by display name"));
}

#[test]
fn unique_handles_leave_distinct_handles_alone() {
    let mut handles = vec!["@Maya".to_string(), "@Sam".to_string()];
    unique_handles(&mut handles, &["a".into(), "b".into()]);
    assert_eq!(handles, ["@Maya", "@Sam"]);
}
