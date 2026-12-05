use axum::{
    extract::FromRequestParts,
    http::{request::Parts, StatusCode},
    Json,
};
use chrono::Utc;
use ek_core::{tenant::TenantCtx, UserRole};
use uuid::Uuid;

use crate::state::AppState;

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub role: UserRole,
    pub tenant: Option<TenantCtx>,
}

#[derive(Debug, Clone)]
pub struct OrgAdminUser(pub AuthUser);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = (StatusCode, Json<serde_json::Value>);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let auth_header = parts
            .headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(|s| s.trim().to_string());

        let Some(token) = auth_header else {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "status": "ERROR",
                    "message": "Missing bearer token."
                })),
            ));
        };

        let mut sessions = state.sessions.write().await;
        let Ok(user_id) = sessions.validate_and_touch(&token, Utc::now()) else {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "status": "ERROR",
                    "message": "Unauthorized — verify your identity."
                })),
            ));
        };
        drop(sessions);

        let row: Option<(String, Option<Uuid>)> = sqlx::query_as(
            "SELECT role, organization_id FROM users WHERE id = $1 AND is_active = TRUE",
        )
        .bind(user_id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "status": "ERROR", "message": "Database error." })),
            )
        })?;

        let Some((role_str, org_id)) = row else {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "status": "ERROR", "message": "User not found." })),
            ));
        };

        let role = match role_str.as_str() {
            "SUPERADMIN" => UserRole::Superadmin,
            "ORG_ADMIN" => UserRole::OrgAdmin,
            "FACULTY" => UserRole::Faculty,
            _ => UserRole::Student,
        };

        Ok(AuthUser {
            user_id,
            role,
            tenant: org_id.map(TenantCtx::new),
        })
    }
}

impl FromRequestParts<AppState> for OrgAdminUser {
    type Rejection = (StatusCode, Json<serde_json::Value>);

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        if user.role != UserRole::OrgAdmin && user.role != UserRole::Superadmin {
            return Err((
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({
                    "status": "ERROR",
                    "message": "Admin access required."
                })),
            ));
        }
        Ok(OrgAdminUser(user))
    }
}
