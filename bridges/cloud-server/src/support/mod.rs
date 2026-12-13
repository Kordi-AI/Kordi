mod agent;
mod config;
mod mailer;
mod routes;
mod tickets;

use std::sync::Arc;

pub use agent::{bootstrap_support_agent, message_targets_support_agent, support_contact};
pub use config::{PendingSupportConfig, SupportConfig, SupportConfigError, SupportProviderAuth};
pub use routes::routes;

use mailer::SupportMailer;

#[derive(Clone)]
pub struct SupportService {
    config: SupportConfig,
    mailer: Option<Arc<SupportMailer>>,
}

impl SupportService {
    pub fn new(config: SupportConfig) -> Self {
        let mailer = SupportMailer::from_env(&config).map(Arc::new);
        Self { config, mailer }
    }

    pub fn config(&self) -> &SupportConfig {
        &self.config
    }

    pub fn mail_delivery_enabled(&self) -> bool {
        self.mailer.is_some()
    }

    /// Sends a plain-text notice to the support inbox. `Ok(false)` when mail
    /// delivery is not configured.
    pub async fn send_notice(&self, subject: &str, body: String) -> Result<bool, String> {
        match self.mailer.as_ref() {
            Some(mailer) => mailer.send_notice(subject, body).await.map(|()| true),
            None => Ok(false),
        }
    }

    pub async fn deliver_ticket(&self, pool: &sqlx_postgres::PgPool, ticket_id: &str) {
        let Some(mailer) = self.mailer.as_ref() else {
            return;
        };
        if let Err(error) = tickets::deliver_ticket(pool, mailer, Some(ticket_id)).await {
            eprintln!("[support] deliver ticket {ticket_id}: {error}");
        }
    }
}

pub fn spawn_ticket_worker(state: Arc<crate::server::ServerState>) {
    let mailer = state.support().and_then(|service| service.mailer.clone());
    if mailer.is_none() {
        println!("Kordi support tickets are durable; email delivery is disabled until SMTP is configured");
    }

    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
        loop {
            interval.tick().await;
            if let Err(error) = tickets::expire_exhausted_notifications(state.db_pool()).await {
                eprintln!("[support] expire exhausted notifications: {error}");
            }
            let Some(mailer) = mailer.as_deref() else {
                continue;
            };
            for _ in 0..10 {
                let delivered = match tickets::deliver_ticket(state.db_pool(), mailer, None).await {
                    Ok(value) => value,
                    Err(error) => {
                        eprintln!("[support] ticket delivery worker: {error}");
                        break;
                    }
                };
                if !delivered {
                    break;
                }
            }
        }
    });
}
