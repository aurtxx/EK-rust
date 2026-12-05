mod ui;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, patch, post},
    Json, Router,
};
use chrono::{Duration, Utc};
use ek_core::{
    AttemptStatus, ExamStatus, Examination, ExaminationAttempt, Organization, SessionStore, User,
    UserRole,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    inner: Arc<RwLock<ServerData>>,
}

struct ServerData {
    sessions: SessionStore,
    users: Vec<(User, String)>,
    exams: Vec<Examination>,
    attempts: HashMap<Uuid, ExaminationAttempt>,
}

impl Default for ServerData {
    fn default() -> Self {
        let now = Utc::now();
        let org = Organization {
            id: Uuid::new_v4(),
            name: "Exam-Kraft Academy".to_string(),
            slug: "exam-kraft-academy".to_string(),
            is_active: true,
        };
        let admin = User {
            id: Uuid::new_v4(),
            username: "orgadmin@exam-kraft.local".to_string(),
            role: UserRole::OrgAdmin,
            organization_id: Some(org.id),
            full_name: "Exam-Kraft Org Administrator".to_string(),
        };
        let student = User {
            id: Uuid::new_v4(),
            username: "candidate101@exam-kraft.local".to_string(),
            role: UserRole::Student,
            organization_id: Some(org.id),
            full_name: "Candidate 101".to_string(),
        };
        let exam = Examination {
            id: Uuid::new_v4(),
            organization_id: org.id,
            name: "JEE Main Mock 1".to_string(),
            duration_minutes: 60,
            status: ExamStatus::Ongoing,
        };
        let attempt = ExaminationAttempt {
            id: Uuid::new_v4(),
            examination_id: exam.id,
            user_id: student.id,
            status: AttemptStatus::InProgress,
            started_at: now - Duration::minutes(15),
            server_deadline: now + Duration::minutes(45),
            answered_count: 12,
        };
        let mut attempts = HashMap::new();
        attempts.insert(attempt.id, attempt);

        Self {
            sessions: SessionStore::new(900),
            users: vec![
                (admin, "OrgAdmin@123456".to_string()),
                (student, "Student@123456".to_string()),
            ],
            exams: vec![exam],
            attempts,
        }
    }
}

#[derive(Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Serialize)]
struct LoginResponse {
    status: &'static str,
    access: String,
    user: User,
}

#[derive(Deserialize)]
struct ExtendRequest {
    extra_minutes: i64,
}

fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    let val = headers.get("authorization")?.to_str().ok()?;
    val.strip_prefix("Bearer ").map(|s| s.trim().to_string())
}

async fn system_status() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "OK",
        "engine": "ek-server (Rust/Axum)",
    }))
}

async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> impl IntoResponse {
    let username = payload.username.trim();
    let password = payload.password.trim();
    let mut guard = state.inner.write().await;

    let found = guard
        .users
        .iter()
        .find(|(u, pw)| u.username == username && pw == password)
        .map(|(u, _)| u.clone());

    match found {
        Some(user) => {
            let token = guard.sessions.issue_token(user.id, Utc::now());
            (
                StatusCode::OK,
                Json(serde_json::json!(LoginResponse {
                    status: "SUCCESS",
                    access: token,
                    user,
                })),
            )
        }
        None => (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "status": "ERROR",
                "code": "INVALID_CREDENTIALS",
                "message": "Invalid username or password provided."
            })),
        ),
    }
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    let Some(token) = extract_bearer(&headers) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "status": "ERROR", "message": "Missing bearer token." })),
        );
    };
    let mut guard = state.inner.write().await;
    let Ok(uid) = guard.sessions.validate_and_touch(&token, Utc::now()) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "status": "ERROR", "message": "Unauthorized — verify your identity." })),
        );
    };
    match guard.users.iter().find(|(u, _)| u.id == uid).map(|(u, _)| u.clone()) {
        Some(user) => (StatusCode::OK, Json(serde_json::json!({ "status": "SUCCESS", "user": user }))),
        None => (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "status": "ERROR" }))),
    }
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Some(token) = extract_bearer(&headers) {
        let mut guard = state.inner.write().await;
        guard.sessions.logout_all_tabs(&token, Utc::now());
    }
    (
        StatusCode::OK,
        Json(serde_json::json!({ "status": "SUCCESS", "message": "Logged out across all tabs." })),
    )
}

async fn list_exams(State(state): State<AppState>) -> impl IntoResponse {
    let guard = state.inner.read().await;
    Json(serde_json::json!({ "examinations": guard.exams }))
}

async fn live_status(State(state): State<AppState>, Path(exam_id): Path<Uuid>) -> impl IntoResponse {
    let guard = state.inner.read().await;
    let Some(exam) = guard.exams.iter().find(|e| e.id == exam_id) else {
        return (StatusCode::NOT_FOUND, Json(serde_json::json!({ "status": "ERROR" })));
    };
    let now = Utc::now();
    let candidates: Vec<_> = guard
        .attempts
        .values()
        .filter(|a| a.examination_id == exam_id)
        .map(|a| {
            serde_json::json!({
                "attempt_id": a.id,
                "user_id": a.user_id,
                "status": a.status,
                "remaining_seconds": a.remaining_seconds(now),
                "answered_count": a.answered_count,
            })
        })
        .collect();
    (
        StatusCode::OK,
        Json(serde_json::json!({ "status": "SUCCESS", "exam": exam, "candidates": candidates })),
    )
}

async fn extend_attempt(
    State(state): State<AppState>,
    Path(attempt_id): Path<Uuid>,
    Json(payload): Json<ExtendRequest>,
) -> impl IntoResponse {
    let mut guard = state.inner.write().await;
    let Some(attempt) = guard.attempts.get_mut(&attempt_id) else {
        return (StatusCode::NOT_FOUND, Json(serde_json::json!({ "status": "ERROR" })));
    };
    match attempt.extend_deadline(payload.extra_minutes) {
        Ok(()) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "status": "SUCCESS",
                "attempt_id": attempt.id,
                "remaining_seconds": attempt.remaining_seconds(Utc::now()),
            })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "status": "ERROR", "message": e.to_string() })),
        ),
    }
}

async fn csv_template() -> impl IntoResponse {
    (
        StatusCode::OK,
        [(
            "content-type",
            "text/csv",
        )],
        "section,question_type,content_text,option_a,option_b,option_c,option_d,correct_answer,positive_marks,negative_marks,explanation\n",
    )
}

#[tokio::main]
async fn main() {
    let state = AppState {
        inner: Arc::new(RwLock::new(ServerData::default())),
    };

    let app = Router::new()
        .route("/", get(ui::login_page))
        .route("/login", get(ui::login_page))
        .route("/admin-portal", get(|| ui::portal_page("Admin Portal")))
        .route("/teacher", get(|| ui::portal_page("Teacher Studio")))
        .route("/student", get(|| ui::portal_page("Student Portal")))
        .route("/api/v1/core/system-status/", get(system_status))
        .route("/api/v1/auth/login/", post(login))
        .route("/api/v1/auth/me/", get(me))
        .route("/api/v1/auth/logout/", post(logout))
        .route("/api/v1/examinations/", get(list_exams))
        .route("/api/v1/examinations/{id}/live-status/", get(live_status))
        .route("/api/v1/attempts/{id}/extend/", patch(extend_attempt))
        .route("/api/v1/question-papers/csv-template/", get(csv_template))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080")
        .await
        .expect("bind 127.0.0.1:8080");
    println!("EK-rust server listening on http://127.0.0.1:8080");
    axum::serve(listener, app).await.expect("serve axum");
}
