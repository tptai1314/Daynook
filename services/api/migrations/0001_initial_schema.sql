-- Daynook Initial PostgreSQL Schema (Migration 0001)
-- Defines global_sync_seq, all 23 domain/system tables, CHECK/UNIQUE constraints,
-- sync metadata, indexes, and built-in curated chill audio tracks seed.

CREATE SEQUENCE IF NOT EXISTS global_sync_seq START 1;

-- ============================================================================
-- 1. Identity, Auth & Personalization
-- ============================================================================

CREATE TABLE users (
    id UUID PRIMARY KEY,
    email TEXT NOT NULL UNIQUE CHECK (char_length(email) BETWEEN 3 AND 255),
    password_hash TEXT NOT NULL,
    display_name TEXT NOT NULL DEFAULT '' CHECK (char_length(display_name) <= 100),
    timezone TEXT NOT NULL DEFAULT 'Asia/Ho_Chi_Minh',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE refresh_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_refresh_tokens_active_user
    ON refresh_tokens (user_id)
    WHERE revoked_at IS NULL;

CREATE TABLE password_reset_tokens (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_password_reset_tokens_active_user
    ON password_reset_tokens (user_id)
    WHERE used_at IS NULL;

CREATE TABLE user_preferences (
    user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    aesthetic_mode TEXT NOT NULL DEFAULT 'hand-drawn'
        CHECK (aesthetic_mode IN ('hand-drawn', 'basic')),
    color_palette TEXT NOT NULL DEFAULT 'bamboo-green'
        CHECK (color_palette IN (
            'bamboo-green',
            'pastel-blossom',
            'minimal-mono',
            'warm-latte',
            'ocean-mist',
            'sunset-clay',
            'lavender-dusk',
            'forest-moss',
            'nordic-slate',
            'honey-ochre'
        )),
    theme_mode TEXT NOT NULL DEFAULT 'light'
        CHECK (theme_mode IN ('light', 'pure-dark')),
    block_orders JSONB NOT NULL DEFAULT '{
        "today": ["up_next", "tasks", "daily_note"],
        "habits": ["summary", "grid", "charts"],
        "weekly": ["header", "days", "progress"],
        "yearly": ["vision", "ring", "months"]
    }'::jsonb,
    pomodoro_alarm_volume SMALLINT NOT NULL DEFAULT 80
        CHECK (pomodoro_alarm_volume BETWEEN 0 AND 100),
    goal_group_by_area BOOLEAN NOT NULL DEFAULT true,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb
);

-- ============================================================================
-- 2. MOD-02: Goals & Life Areas
-- ============================================================================

CREATE TABLE life_areas (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 60),
    color_token TEXT NOT NULL,
    icon TEXT NOT NULL,
    is_default BOOLEAN NOT NULL DEFAULT false,
    sort_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb
);

CREATE UNIQUE INDEX uq_life_areas_active_name
    ON life_areas (user_id, lower(btrim(name)))
    WHERE deleted_at IS NULL;

CREATE INDEX idx_life_areas_user_sync
    ON life_areas (user_id, sync_seq);

CREATE TABLE goals (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    life_area_id UUID NOT NULL REFERENCES life_areas(id),
    title TEXT NOT NULL CHECK (char_length(btrim(title)) BETWEEN 1 AND 200),
    description TEXT NOT NULL DEFAULT '' CHECK (char_length(description) <= 2000),
    start_date DATE NOT NULL,
    due_date DATE NOT NULL,
    status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'completed', 'archived')),
    completed_at TIMESTAMPTZ NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb,
    CHECK (due_date >= start_date)
);

CREATE INDEX idx_goals_user_active
    ON goals (user_id, due_date)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_goals_user_sync
    ON goals (user_id, sync_seq);

CREATE TABLE goal_steps (
    id UUID PRIMARY KEY,
    goal_id UUID NOT NULL REFERENCES goals(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (char_length(btrim(title)) BETWEEN 1 AND 200),
    due_date DATE NULL,
    is_completed BOOLEAN NOT NULL DEFAULT false,
    completed_at TIMESTAMPTZ NULL,
    sort_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb
);

CREATE INDEX idx_goal_steps_goal_active
    ON goal_steps (goal_id, sort_order)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_goal_steps_user_due
    ON goal_steps (user_id, due_date)
    WHERE due_date IS NOT NULL AND deleted_at IS NULL;

CREATE INDEX idx_goal_steps_user_sync
    ON goal_steps (user_id, sync_seq);

-- ============================================================================
-- 3. MOD-01: Daily Tasks, Subtasks, Recurrence & Daily Notes
-- ============================================================================

CREATE TABLE recurrence_rules (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    rule_type TEXT NOT NULL
        CHECK (rule_type IN ('weekly_days', 'monthly_day', 'monthly_nth_weekday', 'every_n_days')),
    weekdays SMALLINT[] NULL,
    day_of_month SMALLINT NULL CHECK (day_of_month IS NULL OR day_of_month BETWEEN 1 AND 31),
    nth_week SMALLINT NULL CHECK (nth_week IS NULL OR nth_week BETWEEN 1 AND 5),
    nth_weekday SMALLINT NULL CHECK (nth_weekday IS NULL OR nth_weekday BETWEEN 1 AND 7),
    interval_days INT NULL CHECK (interval_days IS NULL OR interval_days >= 1),
    start_date DATE NOT NULL,
    end_date DATE NULL CHECK (end_date IS NULL OR end_date >= start_date),
    template_title TEXT NOT NULL CHECK (char_length(btrim(template_title)) BETWEEN 1 AND 200),
    template_priority TEXT NOT NULL DEFAULT 'normal'
        CHECK (template_priority IN ('urgent_important', 'normal')),
    template_due_time TIME NULL,
    template_reminder_minutes SMALLINT NULL
        CHECK (template_reminder_minutes IS NULL OR template_reminder_minutes IN (5, 10, 15, 30)),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb
);

CREATE INDEX idx_recurrence_rules_user_active
    ON recurrence_rules (user_id)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_recurrence_rules_user_sync
    ON recurrence_rules (user_id, sync_seq);

CREATE TABLE tasks (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (char_length(btrim(title)) BETWEEN 1 AND 200),
    scheduled_date DATE NOT NULL,
    due_time TIME NULL,
    priority TEXT NOT NULL DEFAULT 'normal'
        CHECK (priority IN ('urgent_important', 'normal')),
    manual_order DOUBLE PRECISION NOT NULL DEFAULT 0,
    is_completed BOOLEAN NOT NULL DEFAULT false,
    completed_at TIMESTAMPTZ NULL,
    reminder_minutes SMALLINT NULL
        CHECK (reminder_minutes IS NULL OR reminder_minutes IN (5, 10, 15, 30)),
    goal_step_id UUID NULL REFERENCES goal_steps(id) ON DELETE CASCADE,
    recurrence_rule_id UUID NULL REFERENCES recurrence_rules(id) ON DELETE SET NULL,
    occurrence_date DATE NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb
);

CREATE INDEX idx_tasks_user_scheduled_active
    ON tasks (user_id, scheduled_date)
    WHERE deleted_at IS NULL;

CREATE UNIQUE INDEX uq_tasks_recurrence_occurrence_active
    ON tasks (recurrence_rule_id, occurrence_date)
    WHERE recurrence_rule_id IS NOT NULL AND deleted_at IS NULL;

CREATE INDEX idx_tasks_user_goal_step_active
    ON tasks (user_id, goal_step_id)
    WHERE goal_step_id IS NOT NULL AND deleted_at IS NULL;

CREATE INDEX idx_tasks_user_sync
    ON tasks (user_id, sync_seq);

CREATE TABLE subtasks (
    id UUID PRIMARY KEY,
    task_id UUID NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (char_length(btrim(title)) BETWEEN 1 AND 200),
    is_completed BOOLEAN NOT NULL DEFAULT false,
    sort_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb
);

CREATE INDEX idx_subtasks_task_active
    ON subtasks (task_id, sort_order)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_subtasks_user_sync
    ON subtasks (user_id, sync_seq);

CREATE TABLE daily_notes (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    note_date DATE NOT NULL,
    content TEXT NOT NULL DEFAULT '' CHECK (char_length(content) <= 10000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb,
    UNIQUE (user_id, note_date)
);

CREATE INDEX idx_daily_notes_user_sync
    ON daily_notes (user_id, sync_seq);

-- ============================================================================
-- 4. MOD-03: Habit Tracker
-- ============================================================================

CREATE TABLE habits (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 120),
    habit_type TEXT NOT NULL CHECK (habit_type IN ('tick', 'numeric')),
    schedule_type TEXT NOT NULL DEFAULT 'daily'
        CHECK (schedule_type IN ('daily', 'weekly_days', 'every_n_days')),
    schedule_weekdays SMALLINT[] NULL,
    schedule_interval_days INT NULL
        CHECK (schedule_interval_days IS NULL OR schedule_interval_days >= 1),
    start_date DATE NOT NULL,
    unit TEXT NULL CHECK (unit IS NULL OR char_length(unit) <= 30),
    target_mode TEXT NULL CHECK (target_mode IS NULL OR target_mode IN ('min', 'max', 'exact')),
    target_value DOUBLE PRECISION NULL,
    sort_order INT NOT NULL DEFAULT 0,
    is_archived BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb,
    CHECK (
        habit_type = 'tick'
        OR (target_mode IS NOT NULL AND target_value IS NOT NULL)
    )
);

CREATE INDEX idx_habits_user_active
    ON habits (user_id, sort_order)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_habits_user_sync
    ON habits (user_id, sync_seq);

CREATE TABLE habit_logs (
    id UUID PRIMARY KEY,
    habit_id UUID NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    log_date DATE NOT NULL,
    is_checked BOOLEAN NULL,
    numeric_value DOUBLE PRECISION NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb,
    UNIQUE (habit_id, log_date)
);

CREATE INDEX idx_habit_logs_user_date
    ON habit_logs (user_id, log_date)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_habit_logs_user_sync
    ON habit_logs (user_id, sync_seq);

-- ============================================================================
-- 5. MOD-04: Weekly & Yearly Planning
-- ============================================================================

CREATE TABLE weekly_plans (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    week_start_date DATE NOT NULL,
    weekly_note TEXT NOT NULL DEFAULT '' CHECK (char_length(weekly_note) <= 5000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb,
    UNIQUE (user_id, week_start_date)
);

CREATE INDEX idx_weekly_plans_user_sync
    ON weekly_plans (user_id, sync_seq);

CREATE TABLE weekly_day_notes (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    note_date DATE NOT NULL,
    content TEXT NOT NULL DEFAULT '' CHECK (char_length(content) <= 1000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb,
    UNIQUE (user_id, note_date)
);

CREATE INDEX idx_weekly_day_notes_user_sync
    ON weekly_day_notes (user_id, sync_seq);

CREATE TABLE yearly_plans (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    year SMALLINT NOT NULL CHECK (year BETWEEN 2000 AND 2100),
    keyword_of_year TEXT NOT NULL DEFAULT '' CHECK (char_length(keyword_of_year) <= 120),
    vision TEXT NOT NULL DEFAULT '' CHECK (char_length(vision) <= 5000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb,
    UNIQUE (user_id, year)
);

CREATE INDEX idx_yearly_plans_user_sync
    ON yearly_plans (user_id, sync_seq);

CREATE TABLE yearly_month_items (
    id UUID PRIMARY KEY,
    yearly_plan_id UUID NOT NULL REFERENCES yearly_plans(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    month SMALLINT NOT NULL CHECK (month BETWEEN 1 AND 12),
    title TEXT NOT NULL CHECK (char_length(btrim(title)) BETWEEN 1 AND 200),
    priority TEXT NOT NULL DEFAULT 'normal'
        CHECK (priority IN ('high', 'medium', 'normal')),
    is_completed BOOLEAN NOT NULL DEFAULT false,
    sort_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb
);

CREATE INDEX idx_yearly_month_items_plan_month
    ON yearly_month_items (yearly_plan_id, month, sort_order)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_yearly_month_items_user_sync
    ON yearly_month_items (user_id, sync_seq);

CREATE TABLE yearly_month_subtasks (
    id UUID PRIMARY KEY,
    month_item_id UUID NOT NULL REFERENCES yearly_month_items(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (char_length(btrim(title)) BETWEEN 1 AND 200),
    is_completed BOOLEAN NOT NULL DEFAULT false,
    sort_order INT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb
);

CREATE INDEX idx_yearly_month_subtasks_item
    ON yearly_month_subtasks (month_item_id, sort_order)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_yearly_month_subtasks_user_sync
    ON yearly_month_subtasks (user_id, sync_seq);

-- ============================================================================
-- 6. MOD-05: Deep Focus (Pomodoro & Daily Forest)
-- ============================================================================

CREATE TABLE focus_sessions (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    task_id UUID NULL REFERENCES tasks(id) ON DELETE SET NULL,
    goal_id UUID NULL REFERENCES goals(id) ON DELETE SET NULL,
    focus_date DATE NOT NULL,
    started_at TIMESTAMPTZ NOT NULL,
    ended_at TIMESTAMPTZ NOT NULL,
    planned_seconds INT NOT NULL CHECK (planned_seconds >= 60),
    actual_seconds INT NOT NULL CHECK (actual_seconds >= 300),
    status TEXT NOT NULL CHECK (status IN ('completed', 'stopped_partial')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb,
    CHECK (ended_at >= started_at)
);

CREATE INDEX idx_focus_sessions_user_date
    ON focus_sessions (user_id, focus_date)
    WHERE deleted_at IS NULL;

CREATE INDEX idx_focus_sessions_user_sync
    ON focus_sessions (user_id, sync_seq);

-- ============================================================================
-- 7. Audio Player, Support & Sync
-- ============================================================================

CREATE TABLE audio_tracks (
    id UUID PRIMARY KEY,
    title TEXT NOT NULL,
    artist TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('vocals', 'instrumental', 'mix')),
    stream_url TEXT NOT NULL,
    duration_seconds INT NOT NULL CHECK (duration_seconds > 0),
    sort_order INT NOT NULL DEFAULT 0
);

CREATE TABLE favorite_audios (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    source_type TEXT NOT NULL CHECK (source_type IN ('builtin', 'youtube')),
    audio_track_id UUID NULL REFERENCES audio_tracks(id) ON DELETE CASCADE,
    youtube_url TEXT NULL,
    custom_title TEXT NOT NULL CHECK (char_length(btrim(custom_title)) BETWEEN 1 AND 150),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMPTZ NULL,
    sync_seq BIGINT NOT NULL DEFAULT nextval('global_sync_seq'),
    field_timestamps JSONB NOT NULL DEFAULT '{}'::jsonb,
    CHECK (
        (source_type = 'builtin' AND audio_track_id IS NOT NULL)
        OR (source_type = 'youtube' AND youtube_url IS NOT NULL)
    )
);

CREATE INDEX idx_favorite_audios_user_active
    ON favorite_audios (user_id)
    WHERE deleted_at IS NULL;

CREATE TABLE feedback_submissions (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    category TEXT NOT NULL CHECK (category IN ('feedback', 'bug')),
    subject TEXT NOT NULL CHECK (char_length(btrim(subject)) BETWEEN 1 AND 150),
    message TEXT NOT NULL CHECK (char_length(btrim(message)) BETWEEN 1 AND 4000),
    client_context JSONB NOT NULL DEFAULT '{}'::jsonb,
    notification_status TEXT NOT NULL DEFAULT 'skipped'
        CHECK (notification_status IN ('sent', 'failed', 'skipped')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_feedback_submissions_user_created
    ON feedback_submissions (user_id, created_at DESC);

CREATE TABLE sync_operations (
    op_id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    entity_type TEXT NOT NULL,
    entity_id UUID NOT NULL,
    processed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    sync_seq BIGINT NOT NULL
);

CREATE INDEX idx_sync_operations_user_seq
    ON sync_operations (user_id, sync_seq);

-- ============================================================================
-- Seed: Built-in Curated Chill Audio Tracks (Có lời / Không lời / Mix)
-- ============================================================================

INSERT INTO audio_tracks (id, title, artist, category, stream_url, duration_seconds, sort_order)
VALUES
    (
        '11111111-1111-4111-8111-111111111101',
        'Sáng Sớm Bên Cửa Sổ (Lo-fi Piano)',
        'Daynook Studio',
        'instrumental',
        '/audio/morning-window-lofi.mp3',
        198,
        1
    ),
    (
        '11111111-1111-4111-8111-111111111102',
        'Mưa Nhẹ Trên Mái Hiên',
        'Daynook Ambient',
        'instrumental',
        '/audio/gentle-rain-porch.mp3',
        240,
        2
    ),
    (
        '11111111-1111-4111-8111-111111111103',
        'Chiều Quán Cà Phê Nhỏ (Acoustic)',
        'Daynook Acoustic',
        'vocals',
        '/audio/afternoon-cafe-acoustic.mp3',
        215,
        3
    ),
    (
        '11111111-1111-4111-8111-111111111104',
        'Thư Giãn Cuối Ngày (Indie Chill)',
        'Daynook Collective',
        'vocals',
        '/audio/evening-unwind-indie.mp3',
        228,
        4
    ),
    (
        '11111111-1111-4111-8111-111111111105',
        'Tập Trung Sâu 45 Phút (Lo-fi & Rain Mix)',
        'Daynook Focus Mix',
        'mix',
        '/audio/deep-focus-lofi-rain-mix.mp3',
        2700,
        5
    ),
    (
        '11111111-1111-4111-8111-111111111106',
        'Nhịp Sổ Tay Sáng Tạo (Study Chill Mix)',
        'Daynook Focus Mix',
        'mix',
        '/audio/notebook-study-chill-mix.mp3',
        1800,
        6
    )
ON CONFLICT (id) DO NOTHING;
