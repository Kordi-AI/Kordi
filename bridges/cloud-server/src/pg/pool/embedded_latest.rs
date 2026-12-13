//! Embedded Postgres migrations from version 193 on, in version order.

use super::{migration_entry::migration, EmbeddedMigration};

/// Migrations from version 193 on.
pub(super) const LATEST_MIGRATIONS: &[EmbeddedMigration] = &[
    migration!(
        193,
        "agent person exchanges",
        "0193_agent_person_exchanges.sql"
    ),
    migration!(
        194,
        "calendar share availability",
        "0194_calendar_share_availability.sql"
    ),
    migration!(195, "agent plan cards", "0195_agent_plan_cards.sql"),
    migration!(
        196,
        "memory categories multi",
        "0196_memory_categories_multi.sql"
    ),
    migration!(
        197,
        "session lookup cache signals",
        "0197_session_lookup_cache_signals.sql"
    ),
    migration!(
        198,
        "agent exchange wait limit",
        "0198_agent_exchange_wait_limit.sql"
    ),
    migration!(199, "facilitator cards", "0199_facilitator_cards.sql"),
    migration!(
        200,
        "common ground rematch",
        "0200_common_ground_rematch.sql"
    ),
    migration!(
        201,
        "cloud run lease attempts",
        "0201_cloud_run_lease_attempts.sql"
    ),
    migration!(
        202,
        "common ground room join requests",
        "0202_common_ground_room_join_requests.sql"
    ),
    migration!(
        203,
        "cloud run lease head start",
        "0203_cloud_run_lease_head_start.sql"
    ),
    migration!(204, "group closed state", "0204_group_closed_state.sql"),
    migration!(
        205,
        "subsession stop reasons",
        "0205_subsession_stop_reasons.sql"
    ),
    migration!(
        206,
        "common ground group invitations",
        "0206_common_ground_group_invitations.sql"
    ),
    migration!(
        207,
        "common ground room gallery",
        "0207_common_ground_room_gallery.sql"
    ),
    migration!(
        208,
        "common ground gallery preview block ids",
        "0208_common_ground_gallery_preview_block_ids.sql"
    ),
    migration!(
        209,
        "deleted account credentials",
        "0209_deleted_account_credentials.sql"
    ),
    migration!(210, "private scheduling", "0210_private_scheduling.sql"),
    migration!(
        211,
        "personal context disclosure",
        "0211_context_disclosure.sql"
    ),
    migration!(
        212,
        "private agent handoff",
        "0212_private_agent_handoff.sql"
    ),
    migration!(
        213,
        "support notification retry exhaustion",
        "0213_support_notification_retry_exhaustion.sql"
    ),
];
