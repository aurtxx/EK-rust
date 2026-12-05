# EK-rust — Exam-Kraft Rust Workspace

Rust implementation of the **Exam-Kraft** core domain & REST API server (`axum` + `tokio` + `serde`).

## Crates
- `crates/ek-core`: Domain models (`Organization`, `User`, `Examination`, `ExaminationAttempt`), deadline extension, and `SessionStore` (inactivity timeout + cross-tab logout revocation).
- `crates/ek-server`: `axum` HTTP server on `127.0.0.1:8080` exposing `/api/v1/core/system-status/`, `/api/v1/auth/{login,me,logout}/`, `/api/v1/examinations/`, `/api/v1/examinations/{id}/live-status/`, `/api/v1/attempts/{id}/extend/`, and `/api/v1/question-papers/csv-template/`.

## Run & Test
```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo run -p ek-server
```
