pub mod auth;
pub mod tenant;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UserRole {
    Superadmin,
    OrgAdmin,
    Faculty,
    Student,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Organization {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub role: UserRole,
    pub organization_id: Option<Uuid>,
    pub full_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExamStatus {
    Draft,
    Published,
    Ongoing,
    Evaluated,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Examination {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub duration_minutes: i64,
    pub status: ExamStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AttemptStatus {
    NotStarted,
    InProgress,
    Submitted,
    AutoSubmitted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExaminationAttempt {
    pub id: Uuid,
    pub examination_id: Uuid,
    pub user_id: Uuid,
    pub status: AttemptStatus,
    pub started_at: DateTime<Utc>,
    pub server_deadline: DateTime<Utc>,
    pub answered_count: usize,
}

impl ExaminationAttempt {
    pub fn remaining_seconds(&self, now: DateTime<Utc>) -> i64 {
        if self.status == AttemptStatus::Submitted || self.status == AttemptStatus::AutoSubmitted {
            return 0;
        }
        (self.server_deadline - now).num_seconds().max(0)
    }

    pub fn extend_deadline(&mut self, extra_minutes: i64) -> Result<(), CoreError> {
        if !(1..=180).contains(&extra_minutes) {
            return Err(CoreError::InvalidExtensionMinutes);
        }
        self.server_deadline += Duration::minutes(extra_minutes);
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("session revoked or expired due to inactivity")]
    SessionUnauthorized,
    #[error("extra_minutes must be between 1 and 180")]
    InvalidExtensionMinutes,
}

#[derive(Debug, Default)]
pub struct SessionStore {
    pub timeout_seconds: i64,
    pub active_tokens: HashMap<String, (Uuid, DateTime<Utc>, DateTime<Utc>)>,
    pub revoked_tokens: HashSet<String>,
    pub user_logout_ts: HashMap<Uuid, DateTime<Utc>>,
}

impl SessionStore {
    pub fn new(timeout_seconds: i64) -> Self {
        Self {
            timeout_seconds,
            ..Default::default()
        }
    }

    pub fn issue_token(&mut self, user_id: Uuid, now: DateTime<Utc>) -> String {
        let token = Uuid::new_v4().to_string();
        self.active_tokens.insert(token.clone(), (user_id, now, now));
        token
    }

    pub fn validate_and_touch(
        &mut self,
        token: &str,
        now: DateTime<Utc>,
    ) -> Result<Uuid, CoreError> {
        if self.revoked_tokens.contains(token) {
            return Err(CoreError::SessionUnauthorized);
        }
        let (user_id, issued_at, last_active) = self
            .active_tokens
            .get_mut(token)
            .ok_or(CoreError::SessionUnauthorized)?;

        if let Some(logout_ts) = self.user_logout_ts.get(user_id) {
            if *issued_at <= *logout_ts {
                return Err(CoreError::SessionUnauthorized);
            }
        }

        if self.timeout_seconds > 0 && (now - *last_active).num_seconds() > self.timeout_seconds {
            let uid = *user_id;
            self.revoked_tokens.insert(token.to_string());
            let _ = uid;
            return Err(CoreError::SessionUnauthorized);
        }

        *last_active = now;
        Ok(*user_id)
    }

    pub fn logout_all_tabs(&mut self, token: &str, now: DateTime<Utc>) {
        if let Some((user_id, _, _)) = self.active_tokens.get(token).copied() {
            self.user_logout_ts.insert(user_id, now);
        }
        self.revoked_tokens.insert(token.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_inactivity_and_cross_tab_logout() {
        let mut store = SessionStore::new(60);
        let uid = Uuid::new_v4();
        let t0 = Utc::now();

        let tab_a = store.issue_token(uid, t0);
        let tab_b = store.issue_token(uid, t0);

        assert_eq!(store.validate_and_touch(&tab_a, t0 + Duration::seconds(10)).unwrap(), uid);
        store.logout_all_tabs(&tab_a, t0 + Duration::seconds(15));

        assert!(store.validate_and_touch(&tab_a, t0 + Duration::seconds(16)).is_err());
        assert!(store.validate_and_touch(&tab_b, t0 + Duration::seconds(16)).is_err());
    }

    #[test]
    fn attempt_deadline_extension() {
        let now = Utc::now();
        let mut att = ExaminationAttempt {
            id: Uuid::new_v4(),
            examination_id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            status: AttemptStatus::InProgress,
            started_at: now,
            server_deadline: now + Duration::minutes(30),
            answered_count: 5,
        };
        assert!(att.extend_deadline(15).is_ok());
        assert!(att.remaining_seconds(now) >= 45 * 60 - 1);
        assert!(att.extend_deadline(0).is_err());
    }
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionOption {
    pub key: String,
    pub text: String,
    pub is_correct: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionPaper {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub exam_type: String,
    pub duration_minutes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Question {
    pub id: Uuid,
    pub paper_id: Uuid,
    pub section: String,
    pub question_type: String,
    pub content_text: String,
    pub options: Vec<QuestionOption>,
    pub key: String,
    pub positive_marks: f64,
    pub negative_marks: f64,
    pub explanation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PaletteState {
    NotVisited,
    NotAnswered,
    Answered,
    MarkedForReview,
    AnsweredAndMarked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateResponse {
    pub question_id: Uuid,
    pub selected_answer: Option<String>,
    pub palette_state: PaletteState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamResult {
    pub id: Uuid,
    pub attempt_id: Uuid,
    pub examination_id: Uuid,
    pub user_id: Uuid,
    pub total_score: f64,
    pub max_score: f64,
    pub percentage: f64,
}

pub fn evaluate_attempt(
    attempt: &ExaminationAttempt,
    questions: &[Question],
    responses: &[CandidateResponse],
) -> ExamResult {
    let mut total_score = 0.0;
    let mut max_score = 0.0;
    let resp_map: HashMap<Uuid, &CandidateResponse> =
        responses.iter().map(|r| (r.question_id, r)).collect();

    for q in questions {
        max_score += q.positive_marks;
        if let Some(resp) = resp_map.get(&q.id) {
            if let Some(ans) = &resp.selected_answer {
                let clean = ans.trim();
                if !clean.is_empty() {
                    if clean.eq_ignore_ascii_case(q.key.trim()) {
                        total_score += q.positive_marks;
                    } else {
                        total_score -= q.negative_marks;
                    }
                }
            }
        }
    }

    let percentage = if max_score > 0.0 {
        (total_score / max_score) * 100.0
    } else {
        0.0
    };

    ExamResult {
        id: Uuid::new_v4(),
        attempt_id: attempt.id,
        examination_id: attempt.examination_id,
        user_id: attempt.user_id,
        total_score,
        max_score,
        percentage,
    }
}
