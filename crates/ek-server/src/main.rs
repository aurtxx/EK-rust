mod extractors;
mod state;
mod tasks;
mod ui;
mod vault;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, patch, post},
    Json, Router,
};
use chrono::Utc;
use ek_core::auth::verify_password;
use extractors::{AuthUser, OrgAdminUser};
use serde::Deserialize;
use sqlx::postgres::PgPoolOptions;
use state::AppState;
use uuid::Uuid;

#[derive(Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Deserialize)]
struct ExtendRequest {
    extra_minutes: i64,
}

#[derive(Deserialize)]
struct SaveResponseRequest {
    question_id: Uuid,
    selected_answer: Option<String>,
    palette_state: Option<String>,
}

fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|s| s.trim().to_string())
}

async fn system_status(State(state): State<AppState>) -> impl IntoResponse {
    let db_ok = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.db)
        .await
        .is_ok();
    Json(serde_json::json!({
        "status": if db_ok { "OK" } else { "DEGRADED" },
        "engine": "ek-server (Rust/Axum + sqlx Postgres)",
        "database": db_ok,
    }))
}

async fn login(State(state): State<AppState>, Json(payload): Json<LoginRequest>) -> impl IntoResponse {
    let username = payload.username.trim();
    let password = payload.password.trim();

    let row: Option<(Uuid, String, String, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT id, password_hash, role, organization_id, full_name \
         FROM users WHERE username = $1 AND is_active = TRUE",
    )
    .bind(username)
    .fetch_optional(&state.db)
    .await
    .unwrap_or(None);

    let Some((user_id, password_hash, role, org_id, full_name)) = row else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "status": "ERROR",
                "code": "INVALID_CREDENTIALS",
                "message": "Invalid username or password provided."
            })),
        );
    };

    if !verify_password(password, &password_hash) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "status": "ERROR",
                "code": "INVALID_CREDENTIALS",
                "message": "Invalid username or password provided."
            })),
        );
    }

    let token = state.sessions.write().await.issue_token(user_id, Utc::now());
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "SUCCESS",
            "access": token,
            "user": {
                "id": user_id,
                "username": username,
                "role": role,
                "organization_id": org_id,
                "full_name": full_name,
            }
        })),
    )
}

async fn me(auth: AuthUser, State(state): State<AppState>) -> impl IntoResponse {
    let row: Option<(String, String, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT username, role, organization_id, full_name FROM users WHERE id = $1",
    )
    .bind(auth.user_id)
    .fetch_optional(&state.db)
    .await
    .unwrap_or(None);

    match row {
        Some((username, role, org_id, full_name)) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "status": "SUCCESS",
                "user": {
                    "id": auth.user_id,
                    "username": username,
                    "role": role,
                    "organization_id": org_id,
                    "full_name": full_name,
                }
            })),
        ),
        None => (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "status": "ERROR" }))),
    }
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Some(token) = extract_bearer(&headers) {
        state.sessions.write().await.logout_all_tabs(&token, Utc::now());
    }
    Json(serde_json::json!({ "status": "SUCCESS", "message": "Logged out across all tabs." }))
}

async fn list_exams(auth: AuthUser, State(state): State<AppState>) -> impl IntoResponse {
    let Some(tenant) = auth.tenant else {
        return Json(serde_json::json!({ "examinations": [] }));
    };
    let rows: Vec<(Uuid, String, i64, String)> = sqlx::query_as(
        "SELECT id, name, duration_minutes, status FROM examinations WHERE organization_id = $1",
    )
    .bind(tenant.org_id())
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    let exams: Vec<_> = rows
        .into_iter()
        .map(|(id, name, duration_minutes, status)| {
            serde_json::json!({
                "id": id,
                "name": name,
                "duration_minutes": duration_minutes,
                "status": status,
            })
        })
        .collect();
    Json(serde_json::json!({ "examinations": exams }))
}

async fn extend_attempt(
    OrgAdminUser(auth): OrgAdminUser,
    State(state): State<AppState>,
    Path(attempt_id): Path<Uuid>,
    Json(payload): Json<ExtendRequest>,
) -> impl IntoResponse {
    if !(1..=180).contains(&payload.extra_minutes) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "status": "ERROR", "message": "extra_minutes must be 1..180." })),
        );
    }
    let org_id = auth.tenant.map(|t| t.org_id());
    let updated = sqlx::query(
        "UPDATE attempts a SET server_deadline = a.server_deadline + ($1 || ' minutes')::interval \
         FROM examinations e \
         WHERE a.id = $2 AND a.examination_id = e.id AND ($3::uuid IS NULL OR e.organization_id = $3)",
    )
    .bind(payload.extra_minutes.to_string())
    .bind(attempt_id)
    .bind(org_id)
    .execute(&state.db)
    .await;

    match updated {
        Ok(res) if res.rows_affected() > 0 => (
            StatusCode::OK,
            Json(serde_json::json!({ "status": "SUCCESS", "attempt_id": attempt_id })),
        ),
        _ => (StatusCode::NOT_FOUND, Json(serde_json::json!({ "status": "ERROR" }))),
    }
}

async fn save_response(
    auth: AuthUser,
    State(state): State<AppState>,
    Path(attempt_id): Path<Uuid>,
    Json(payload): Json<SaveResponseRequest>,
) -> impl IntoResponse {
    let p_state = payload.palette_state.unwrap_or_else(|| {
        if payload.selected_answer.is_some() {
            "ANSWERED".to_string()
        } else {
            "NOT_ANSWERED".to_string()
        }
    });

    let res = sqlx::query(
        "INSERT INTO candidate_responses (attempt_id, question_id, selected_answer, palette_state) \
         SELECT a.id, $2, $3, $4 FROM attempts a WHERE a.id = $1 AND a.user_id = $5 \
         ON CONFLICT (attempt_id, question_id) DO UPDATE \
         SET selected_answer = EXCLUDED.selected_answer, palette_state = EXCLUDED.palette_state",
    )
    .bind(attempt_id)
    .bind(payload.question_id)
    .bind(&payload.selected_answer)
    .bind(&p_state)
    .bind(auth.user_id)
    .execute(&state.db)
    .await;

    match res {
        Ok(r) if r.rows_affected() > 0 => (StatusCode::OK, Json(serde_json::json!({ "status": "SUCCESS" }))),
        _ => (StatusCode::NOT_FOUND, Json(serde_json::json!({ "status": "ERROR" }))),
    }
}

async fn csv_template() -> impl IntoResponse {
    (
        StatusCode::OK,
        [("content-type", "text/csv")],
        "section,question_type,content_text,option_a,option_b,option_c,option_d,correct_answer,positive_marks,negative_marks,explanation\n",
    )
}

#[tokio::main]
async fn main() {
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@127.0.0.1:5432/exam_kraft".to_string());
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".to_string());
    let inactivity_timeout: i64 = std::env::var("SESSION_INACTIVITY_TIMEOUT_SECONDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(900);

    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await
        .expect("connect to PostgreSQL");

    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .expect("run sqlx migrations");

    tasks::spawn_auto_submit_watchdog(db.clone());
    let state = AppState::new(db, inactivity_timeout);

    let app = Router::new()
        .route("/", get(ui::login_page))
        .route("/login", get(ui::login_page))
        .route("/admin-portal", get(|| ui::portal_page("Admin Portal")))
        .route("/teacher", get(|| ui::portal_page("Teacher Studio")))
        .route("/teacher/question-bank", get(|| ui::portal_page("Question Bank")))
        .route("/student", get(|| ui::portal_page("Student Portal")))
        .route("/student/results", get(|| ui::portal_page("Results History")))
        .route("/api/v1/core/system-status/", get(system_status))
        .route("/api/v1/auth/login/", post(login))
        .route("/api/v1/auth/me/", get(me))
        .route("/api/v1/auth/logout/", post(logout))
        .route("/api/v1/question-papers/csv-template/", get(csv_template))
        .route("/api/v1/examinations/", get(list_exams))
        .route("/api/v1/attempts/{id}/save_response/", post(save_response))
        .route("/api/v1/attempts/{id}/extend/", patch(extend_attempt))
        .with_state(state);

    let addr = format!("{host}:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("bind listener");
    println!("EK-rust production server listening on http://{addr}");
    axum::serve(listener, app).await.expect("serve axum");
}
