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
    evaluate_attempt, AttemptStatus, CandidateResponse, ExamResult, ExamStatus, Examination,
    ExaminationAttempt, Organization, PaletteState, Question, QuestionOption, QuestionPaper,
    SessionStore, User, UserRole,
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
    papers: Vec<QuestionPaper>,
    questions: Vec<Question>,
    exams: Vec<Examination>,
    exam_questions: HashMap<Uuid, Vec<Uuid>>,
    attempts: HashMap<Uuid, ExaminationAttempt>,
    responses: HashMap<Uuid, Vec<CandidateResponse>>,
    results: Vec<ExamResult>,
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
        let paper = QuestionPaper {
            id: Uuid::new_v4(),
            organization_id: org.id,
            name: "JEE Physics Mock Paper".to_string(),
            exam_type: "JEE-Main".to_string(),
            duration_minutes: 60,
        };
        let q1 = Question {
            id: Uuid::new_v4(),
            paper_id: paper.id,
            section: "Physics".to_string(),
            question_type: "MCQ_SINGLE".to_string(),
            content_text: "What is the SI unit of force?".to_string(),
            options: vec![
                QuestionOption { key: "A".into(), text: "Newton".into(), is_correct: true },
                QuestionOption { key: "B".into(), text: "Joule".into(), is_correct: false },
                QuestionOption { key: "C".into(), text: "Watt".into(), is_correct: false },
                QuestionOption { key: "D".into(), text: "Pascal".into(), is_correct: false },
            ],
            key: "A".to_string(),
            positive_marks: 4.0,
            negative_marks: 1.0,
            explanation: "Force is measured in Newtons (N).".to_string(),
        };
        let exam = Examination {
            id: Uuid::new_v4(),
            organization_id: org.id,
            name: "JEE Main Mock 1".to_string(),
            duration_minutes: 60,
            status: ExamStatus::Ongoing,
        };
        let mut exam_questions = HashMap::new();
        exam_questions.insert(exam.id, vec![q1.id]);

        let attempt = ExaminationAttempt {
            id: Uuid::new_v4(),
            examination_id: exam.id,
            user_id: student.id,
            status: AttemptStatus::InProgress,
            started_at: now - Duration::minutes(15),
            server_deadline: now + Duration::minutes(45),
            answered_count: 0,
        };
        let mut attempts = HashMap::new();
        attempts.insert(attempt.id, attempt);

        Self {
            sessions: SessionStore::new(900),
            users: vec![
                (admin, "OrgAdmin@123456".to_string()),
                (student, "Student@123456".to_string()),
            ],
            papers: vec![paper],
            questions: vec![q1],
            exams: vec![exam],
            exam_questions,
            attempts,
            responses: HashMap::new(),
            results: Vec::new(),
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

#[derive(Deserialize)]
struct SaveResponseRequest {
    question_id: Uuid,
    selected_answer: Option<String>,
    palette_state: Option<PaletteState>,
}

fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    let val = headers.get("authorization")?.to_str().ok()?;
    val.strip_prefix("Bearer ").map(|s| s.trim().to_string())
}

async fn system_status() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "OK",
        "engine": "ek-server (Rust/Axum Full Stack)",
    }))
}

async fn login(State(state): State<AppState>, Json(payload): Json<LoginRequest>) -> impl IntoResponse {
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
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "status": "ERROR" })));
    };
    let mut guard = state.inner.write().await;
    let Ok(uid) = guard.sessions.validate_and_touch(&token, Utc::now()) else {
        return (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "status": "ERROR" })));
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
    Json(serde_json::json!({ "status": "SUCCESS", "message": "Logged out across all tabs." }))
}

async fn list_papers(State(state): State<AppState>) -> impl IntoResponse {
    let guard = state.inner.read().await;
    Json(serde_json::json!({ "question_papers": guard.papers }))
}

async fn list_paper_questions(State(state): State<AppState>, Path(paper_id): Path<Uuid>) -> impl IntoResponse {
    let guard = state.inner.read().await;
    let qs: Vec<_> = guard.questions.iter().filter(|q| q.paper_id == paper_id).cloned().collect();
    Json(serde_json::json!({ "questions": qs }))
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

async fn save_response(
    State(state): State<AppState>,
    Path(attempt_id): Path<Uuid>,
    Json(payload): Json<SaveResponseRequest>,
) -> impl IntoResponse {
    let mut guard = state.inner.write().await;
    if !guard.attempts.contains_key(&attempt_id) {
        return (StatusCode::NOT_FOUND, Json(serde_json::json!({ "status": "ERROR" })));
    }
    let list = guard.responses.entry(attempt_id).or_default();
    let palette_state = payload.palette_state.unwrap_or(if payload.selected_answer.is_some() {
        PaletteState::Answered
    } else {
        PaletteState::NotAnswered
    });
    if let Some(existing) = list.iter_mut().find(|r| r.question_id == payload.question_id) {
        existing.selected_answer = payload.selected_answer;
        existing.palette_state = palette_state;
    } else {
        list.push(CandidateResponse {
            question_id: payload.question_id,
            selected_answer: payload.selected_answer,
            palette_state,
        });
    }
    let count = list.iter().filter(|r| r.selected_answer.is_some()).count();
    if let Some(att) = guard.attempts.get_mut(&attempt_id) {
        att.answered_count = count;
    }
    (StatusCode::OK, Json(serde_json::json!({ "status": "SUCCESS", "answered_count": count })))
}

async fn submit_attempt(State(state): State<AppState>, Path(attempt_id): Path<Uuid>) -> impl IntoResponse {
    let mut guard = state.inner.write().await;
    let Some(att) = guard.attempts.get_mut(&attempt_id) else {
        return (StatusCode::NOT_FOUND, Json(serde_json::json!({ "status": "ERROR" })));
    };
    att.status = AttemptStatus::Submitted;
    let att_clone = att.clone();
    let q_ids = guard.exam_questions.get(&att_clone.examination_id).cloned().unwrap_or_default();
    let qs: Vec<_> = guard.questions.iter().filter(|q| q_ids.contains(&q.id)).cloned().collect();
    let resps = guard.responses.get(&attempt_id).cloned().unwrap_or_default();
    let result = evaluate_attempt(&att_clone, &qs, &resps);
    guard.results.push(result.clone());
    (StatusCode::OK, Json(serde_json::json!({ "status": "SUCCESS", "result": result })))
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

async fn student_results(State(state): State<AppState>) -> impl IntoResponse {
    let guard = state.inner.read().await;
    Json(serde_json::json!({ "results": guard.results }))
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
    let state = AppState {
        inner: Arc::new(RwLock::new(ServerData::default())),
    };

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
        .route("/api/v1/question-papers/", get(list_papers))
        .route("/api/v1/question-papers/{id}/questions/", get(list_paper_questions))
        .route("/api/v1/question-papers/csv-template/", get(csv_template))
        .route("/api/v1/examinations/", get(list_exams))
        .route("/api/v1/examinations/{id}/live-status/", get(live_status))
        .route("/api/v1/attempts/{id}/save_response/", post(save_response))
        .route("/api/v1/attempts/{id}/submit/", post(submit_attempt))
        .route("/api/v1/attempts/{id}/extend/", patch(extend_attempt))
        .route("/api/v1/analytics/results/", get(student_results))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080")
        .await
        .expect("bind 127.0.0.1:8080");
    println!("EK-rust server listening on http://127.0.0.1:8080");
    axum::serve(listener, app).await.expect("serve axum");
}
