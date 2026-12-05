-- Initial Exam-Kraft PostgreSQL schema for EK-rust

CREATE TABLE IF NOT EXISTS organizations (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS users (
    id UUID PRIMARY KEY,
    organization_id UUID REFERENCES organizations(id) ON DELETE CASCADE,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL,
    full_name TEXT NOT NULL DEFAULT '',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS question_papers (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    exam_type TEXT NOT NULL DEFAULT 'JEE-Main',
    duration_minutes BIGINT NOT NULL DEFAULT 60
);

CREATE TABLE IF NOT EXISTS questions (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    paper_id UUID NOT NULL REFERENCES question_papers(id) ON DELETE CASCADE,
    section TEXT NOT NULL DEFAULT 'General',
    question_type TEXT NOT NULL DEFAULT 'MCQ_SINGLE',
    content_text TEXT NOT NULL,
    options JSONB NOT NULL DEFAULT '[]'::jsonb,
    answer_key TEXT NOT NULL,
    positive_marks DOUBLE PRECISION NOT NULL DEFAULT 4.0,
    negative_marks DOUBLE PRECISION NOT NULL DEFAULT 1.0,
    explanation TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS examinations (
    id UUID PRIMARY KEY,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    duration_minutes BIGINT NOT NULL DEFAULT 60,
    status TEXT NOT NULL DEFAULT 'DRAFT'
);

CREATE TABLE IF NOT EXISTS exam_question_map (
    examination_id UUID NOT NULL REFERENCES examinations(id) ON DELETE CASCADE,
    question_id UUID NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
    sort_order INT NOT NULL DEFAULT 0,
    PRIMARY KEY (examination_id, question_id)
);

CREATE TABLE IF NOT EXISTS attempts (
    id UUID PRIMARY KEY,
    examination_id UUID NOT NULL REFERENCES examinations(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'IN_PROGRESS',
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    server_deadline TIMESTAMPTZ NOT NULL,
    answered_count INT NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS candidate_responses (
    attempt_id UUID NOT NULL REFERENCES attempts(id) ON DELETE CASCADE,
    question_id UUID NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
    selected_answer TEXT,
    palette_state TEXT NOT NULL DEFAULT 'NOT_VISITED',
    PRIMARY KEY (attempt_id, question_id)
);

CREATE TABLE IF NOT EXISTS exam_results (
    id UUID PRIMARY KEY,
    attempt_id UUID NOT NULL UNIQUE REFERENCES attempts(id) ON DELETE CASCADE,
    examination_id UUID NOT NULL REFERENCES examinations(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    total_score DOUBLE PRECISION NOT NULL,
    max_score DOUBLE PRECISION NOT NULL,
    percentage DOUBLE PRECISION NOT NULL
);
