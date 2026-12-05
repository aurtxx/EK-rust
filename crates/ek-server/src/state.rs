use ek_core::SessionStore;
use sqlx::PgPool;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::vault::AnswerKeyVault;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub sessions: Arc<RwLock<SessionStore>>,
    pub vault: Arc<AnswerKeyVault>,
}

impl AppState {
    pub fn new(db: PgPool, inactivity_timeout_seconds: i64) -> Self {
        Self {
            db,
            sessions: Arc::new(RwLock::new(SessionStore::new(inactivity_timeout_seconds))),
            vault: Arc::new(AnswerKeyVault::default()),
        }
    }
}
