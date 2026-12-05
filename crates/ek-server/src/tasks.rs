use sqlx::PgPool;
use std::time::Duration;

/// Periodically auto-submits any IN_PROGRESS attempts whose server_deadline has passed.
pub fn spawn_auto_submit_watchdog(db: PgPool) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        loop {
            interval.tick().await;
            let _ = sqlx::query(
                "UPDATE attempts SET status = 'AUTO_SUBMITTED' \
                 WHERE status = 'IN_PROGRESS' AND server_deadline < NOW()",
            )
            .execute(&db)
            .await;
        }
    });
}
