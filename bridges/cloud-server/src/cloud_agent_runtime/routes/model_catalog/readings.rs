//! Per-account readings from the OMP route worker: the models an account can
//! use now (`/models`) and how much of its usage is left (`/usage`).
//!
//! Each reading is cached per Kordi account and saved account (a reconnect
//! saves a new snapshot, so it starts fresh):
//!
//! - fresh for 15 minutes; a client's `refresh` reads again once the reading
//!   is 30 seconds old;
//! - served as stale for up to 24 hours when a new read fails;
//! - a failed read is not retried for 30 seconds, so a picker cannot hammer
//!   the provider.
//!
//! The cache lives in this process; a restart only costs one read.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use kordi_model_catalog::AccountListing;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::call_worker;
use crate::cloud_agent_runtime::provider_auth::{
    provider_auth_for_account_route, EnvProviderAuthCipher, ProviderAuthForRunResult,
};
use crate::server::ServerState;

const FRESH: Duration = Duration::from_secs(15 * 60);
const STALE: Duration = Duration::from_secs(24 * 60 * 60);
const FAILURE_BACKOFF: Duration = Duration::from_secs(30);
const MIN_REFRESH_AGE: Duration = Duration::from_secs(30);
const MAX_ENTRIES: usize = 10_000;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReadingState {
    Fresh,
    Stale,
    Failed,
    /// Never read, or the provider has nothing to read.
    None,
}

/// One usage window the provider reported for the whole account.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UsageWindow {
    label: String,
    used_percent: f64,
    /// Epoch milliseconds.
    resets_at: Option<i64>,
}

/// What the worker could read about an account's remaining usage.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum AccountUsage {
    Windows {
        windows: Vec<UsageWindow>,
    },
    /// An API key: billed per use, with no quota.
    UsageBased,
    None,
}

impl AccountUsage {
    /// Only plausible readings are kept; anything else is treated as unread.
    fn valid(self) -> Option<Self> {
        let valid = match &self {
            Self::Windows { windows } => {
                !windows.is_empty()
                    && windows.len() <= 8
                    && windows.iter().all(|window| {
                        (0.0..=100.0).contains(&window.used_percent)
                            && !window.label.is_empty()
                            && window.label.chars().count() <= 24
                    })
            }
            Self::UsageBased | Self::None => true,
        };
        valid.then_some(self)
    }
}

pub(crate) struct Reading<T> {
    pub(crate) value: Option<T>,
    pub(crate) state: ReadingState,
    pub(crate) fetched_at: Option<String>,
}

pub(crate) struct Readings {
    pub(crate) listing: Reading<AccountListing>,
    pub(crate) usage: Reading<AccountUsage>,
}

struct Slot<T> {
    value: Option<(T, Instant, DateTime<Utc>)>,
    failed_at: Option<Instant>,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self {
            value: None,
            failed_at: None,
        }
    }
}

impl<T: Clone> Slot<T> {
    fn needs_read(&self, refresh: bool, now: Instant) -> bool {
        if self
            .failed_at
            .is_some_and(|at| now.duration_since(at) < FAILURE_BACKOFF)
        {
            return false;
        }
        match &self.value {
            Some((_, at, _)) => {
                let age = now.duration_since(*at);
                age >= FRESH || (refresh && age >= MIN_REFRESH_AGE)
            }
            None => true,
        }
    }

    fn record(&mut self, result: Option<T>, now: Instant, wall: DateTime<Utc>) {
        match result {
            Some(value) => {
                self.value = Some((value, now, wall));
                self.failed_at = None;
            }
            None => self.failed_at = Some(now),
        }
    }

    fn reading(&self, now: Instant) -> Reading<T> {
        match &self.value {
            Some((value, at, wall)) if now.duration_since(*at) < STALE => Reading {
                value: Some(value.clone()),
                state: if now.duration_since(*at) < FRESH {
                    ReadingState::Fresh
                } else {
                    ReadingState::Stale
                },
                fetched_at: Some(wall.to_rfc3339()),
            },
            _ => Reading {
                value: None,
                state: if self.failed_at.is_some() {
                    ReadingState::Failed
                } else {
                    ReadingState::None
                },
                fetched_at: None,
            },
        }
    }

    fn expired(&self, now: Instant) -> bool {
        self.value
            .as_ref()
            .is_none_or(|(_, at, _)| now.duration_since(*at) >= STALE)
            && self
                .failed_at
                .is_none_or(|at| now.duration_since(at) >= FAILURE_BACKOFF)
    }
}

#[derive(Default)]
struct Entry {
    listing: Slot<AccountListing>,
    usage: Slot<AccountUsage>,
}

type Cache = HashMap<(String, String), Entry>;

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

fn with_entry<R>(key: &(String, String), apply: impl FnOnce(&mut Entry) -> R) -> R {
    let mut cache = cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if cache.len() >= MAX_ENTRIES && !cache.contains_key(key) {
        let now = Instant::now();
        cache.retain(|_, entry| !(entry.listing.expired(now) && entry.usage.expired(now)));
        if cache.len() >= MAX_ENTRIES {
            cache.clear();
        }
    }
    apply(cache.entry(key.clone()).or_default())
}

/// The saved account's material for the worker, without refresh capability.
async fn claim(
    state: &ServerState,
    account_id: &str,
    snapshot_id: &str,
    provider: &str,
    auth_choice: &str,
) -> Option<Value> {
    let cipher = EnvProviderAuthCipher::from_env().ok()?;
    let route = json!({ "defaultAuthProvider": provider, "defaultAuthChoice": auth_choice });
    match provider_auth_for_account_route(state.db_pool(), Some(&cipher), account_id, &route, None)
        .await
    {
        Ok(ProviderAuthForRunResult::Found(material)) if material.snapshot_id == snapshot_id => {
            serde_json::to_value(&material).ok()
        }
        _ => None,
    }
}

/// The account's cached readings, reading again through the worker when one
/// is due. Never fails: an unread value comes back as `None`.
pub(crate) async fn read(
    state: &ServerState,
    worker: &(String, String),
    account_id: &str,
    snapshot_id: &str,
    provider: &str,
    auth_choice: &str,
    refresh: bool,
) -> Readings {
    let key = (account_id.to_string(), snapshot_id.to_string());
    let started = Instant::now();
    let (read_listing, read_usage) = with_entry(&key, |entry| {
        (
            entry.listing.needs_read(refresh, started),
            entry.usage.needs_read(refresh, started),
        )
    });
    if read_listing || read_usage {
        let material = claim(state, account_id, snapshot_id, provider, auth_choice).await;
        let (listing, usage) = match &material {
            Some(material) => {
                tokio::join!(
                    async {
                        if read_listing {
                            call_worker::<AccountListing>(worker, "/models", material).await
                        } else {
                            None
                        }
                    },
                    async {
                        if read_usage {
                            call_worker::<AccountUsage>(worker, "/usage", material)
                                .await
                                .and_then(AccountUsage::valid)
                        } else {
                            None
                        }
                    },
                )
            }
            None => (None, None),
        };
        let (now, wall) = (Instant::now(), Utc::now());
        with_entry(&key, |entry| {
            if read_listing {
                entry.listing.record(listing, now, wall);
            }
            if read_usage {
                entry.usage.record(usage, now, wall);
            }
        });
    }
    let now = Instant::now();
    with_entry(&key, |entry| Readings {
        listing: entry.listing.reading(now),
        usage: entry.usage.reading(now),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_read_keeps_the_last_reading_as_stale_and_backs_off() {
        let start = Instant::now();
        let mut slot = Slot::<u32>::default();
        assert!(slot.needs_read(false, start));
        slot.record(Some(7), start, Utc::now());
        assert!(!slot.needs_read(false, start + Duration::from_secs(60)));
        assert!(slot.needs_read(true, start + Duration::from_secs(60)));

        let later = start + FRESH + Duration::from_secs(1);
        assert!(slot.needs_read(false, later));
        slot.record(None, later, Utc::now());
        assert!(!slot.needs_read(true, later + Duration::from_secs(5)));
        let reading = slot.reading(later);
        assert_eq!(
            (reading.value, reading.state),
            (Some(7), ReadingState::Stale)
        );

        let gone = start + STALE;
        let reading = slot.reading(gone);
        assert_eq!((reading.value, reading.state), (None, ReadingState::Failed));
    }

    #[test]
    fn implausible_usage_is_treated_as_unread() {
        let window = |used_percent: f64| UsageWindow {
            label: "Weekly".into(),
            used_percent,
            resets_at: None,
        };
        assert!(AccountUsage::Windows {
            windows: vec![window(41.0)]
        }
        .valid()
        .is_some());
        assert!(AccountUsage::Windows {
            windows: vec![window(140.0)]
        }
        .valid()
        .is_none());
        assert!(AccountUsage::Windows { windows: vec![] }.valid().is_none());
    }
}
