-- Verdikt initial schema
-- All tables for the cron management and monitoring platform

-- ─── Extensions ──────────────────────────────────────────────────────────────

CREATE EXTENSION IF NOT EXISTS "uuid-ossp";

-- ─── Users ───────────────────────────────────────────────────────────────────

CREATE TABLE users (
    id          UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    email       VARCHAR(255) NOT NULL UNIQUE,
    hashed_password TEXT NOT NULL,
    full_name   VARCHAR(255) NOT NULL,
    is_active   BOOLEAN NOT NULL DEFAULT true,
    is_superuser BOOLEAN NOT NULL DEFAULT false,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_users_email ON users(email);

-- ─── Organizations ───────────────────────────────────────────────────────────

CREATE TABLE organizations (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    name                    VARCHAR(255) NOT NULL,
    slug                    VARCHAR(255) NOT NULL UNIQUE,
    plan                    VARCHAR(50) NOT NULL DEFAULT 'free',
    stripe_customer_id      VARCHAR(255),
    stripe_subscription_id  VARCHAR(255),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_organizations_slug ON organizations(slug);

-- ─── Organization Members ────────────────────────────────────────────────────

CREATE TABLE organization_members (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role            VARCHAR(50) NOT NULL DEFAULT 'member',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(organization_id, user_id)
);

CREATE INDEX idx_org_members_org ON organization_members(organization_id);
CREATE INDEX idx_org_members_user ON organization_members(user_id);

-- ─── API Keys ────────────────────────────────────────────────────────────────

CREATE TABLE api_keys (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name            VARCHAR(255) NOT NULL,
    hashed_key      TEXT NOT NULL UNIQUE,
    key_prefix      VARCHAR(20) NOT NULL,
    is_active       BOOLEAN NOT NULL DEFAULT true,
    scopes          TEXT NOT NULL DEFAULT '*',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_api_keys_hashed ON api_keys(hashed_key);

-- ─── Servers ─────────────────────────────────────────────────────────────────

CREATE TABLE servers (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name            VARCHAR(255) NOT NULL,
    hostname        VARCHAR(255) NOT NULL,
    ip_address      VARCHAR(45),
    os_info         TEXT,
    agent_version   VARCHAR(50),
    status          VARCHAR(50) NOT NULL DEFAULT 'offline',
    tags            TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(organization_id, hostname)
);

CREATE INDEX idx_servers_org ON servers(organization_id);

-- ─── Jobs ────────────────────────────────────────────────────────────────────

CREATE TABLE jobs (
    id                          UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    organization_id             UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    server_id                   UUID REFERENCES servers(id) ON DELETE SET NULL,
    name                        VARCHAR(255) NOT NULL,
    slug                        VARCHAR(255) NOT NULL,
    command                     TEXT NOT NULL,
    schedule                    VARCHAR(255) NOT NULL,
    timezone                    VARCHAR(100) NOT NULL DEFAULT 'UTC',
    job_type                    VARCHAR(50) NOT NULL DEFAULT 'cron',
    description                 TEXT,
    tags                        TEXT,
    working_directory           TEXT,
    run_as_user                 VARCHAR(255),
    status                      VARCHAR(50) NOT NULL DEFAULT 'new',
    is_active                   BOOLEAN NOT NULL DEFAULT true,
    grace_period_seconds        INTEGER NOT NULL DEFAULT 300,
    failure_tolerance           INTEGER NOT NULL DEFAULT 1,
    schedule_tolerance_seconds  INTEGER NOT NULL DEFAULT 60,
    alert_on_slow               BOOLEAN NOT NULL DEFAULT true,
    slow_threshold_seconds      DOUBLE PRECISION,
    consecutive_failures        INTEGER NOT NULL DEFAULT 0,
    created_at                  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_jobs_org ON jobs(organization_id);
CREATE INDEX idx_jobs_slug ON jobs(slug);
CREATE INDEX idx_jobs_server ON jobs(server_id);
CREATE INDEX idx_jobs_status ON jobs(status);

-- ─── Executions ──────────────────────────────────────────────────────────────

CREATE TABLE executions (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    job_id          UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    server_id       UUID REFERENCES servers(id) ON DELETE SET NULL,
    status          VARCHAR(50) NOT NULL DEFAULT 'running',
    exit_code       INTEGER,
    started_at      TIMESTAMPTZ NOT NULL,
    finished_at     TIMESTAMPTZ,
    duration_seconds DOUBLE PRECISION,
    expected_at     TIMESTAMPTZ,
    stdout          TEXT,
    stderr          TEXT,
    log_size_bytes  INTEGER,
    peak_memory_mb  DOUBLE PRECISION,
    cpu_percent     DOUBLE PRECISION,
    triggered_by    VARCHAR(50) NOT NULL DEFAULT 'schedule',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_executions_job ON executions(job_id);
CREATE INDEX idx_executions_started ON executions(started_at DESC);
CREATE INDEX idx_executions_status ON executions(status);

-- ─── Alert Rules ─────────────────────────────────────────────────────────────

CREATE TABLE alert_rules (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    job_id                  UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    organization_id         UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    alert_type              VARCHAR(50) NOT NULL,
    severity                VARCHAR(50) NOT NULL DEFAULT 'warning',
    is_active               BOOLEAN NOT NULL DEFAULT true,
    threshold_value         INTEGER,
    threshold_unit          VARCHAR(50),
    notification_channels   TEXT NOT NULL DEFAULT 'email',
    notify_after_n_failures INTEGER NOT NULL DEFAULT 1,
    cooldown_minutes        INTEGER NOT NULL DEFAULT 60,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_alert_rules_job ON alert_rules(job_id);

-- ─── Alert Events ────────────────────────────────────────────────────────────

CREATE TABLE alert_events (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    rule_id         UUID NOT NULL REFERENCES alert_rules(id) ON DELETE CASCADE,
    execution_id    UUID REFERENCES executions(id) ON DELETE SET NULL,
    alert_type      VARCHAR(50) NOT NULL,
    severity        VARCHAR(50) NOT NULL,
    message         TEXT NOT NULL,
    is_resolved     BOOLEAN NOT NULL DEFAULT false,
    resolved_at     TIMESTAMPTZ,
    acknowledged_at TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_alert_events_rule ON alert_events(rule_id);
CREATE INDEX idx_alert_events_unresolved ON alert_events(is_resolved) WHERE is_resolved = false;

-- ─── Notification Configs ────────────────────────────────────────────────────

CREATE TABLE notification_configs (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    channel         VARCHAR(50) NOT NULL,
    name            VARCHAR(255) NOT NULL,
    is_active       BOOLEAN NOT NULL DEFAULT true,
    config          TEXT NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ─── Job Metrics ─────────────────────────────────────────────────────────────

CREATE TABLE job_metrics (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    job_id          UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    recorded_at     TIMESTAMPTZ NOT NULL,
    duration_seconds DOUBLE PRECISION,
    exit_code       INTEGER,
    success         BOOLEAN,
    log_size_bytes  INTEGER,
    peak_memory_mb  DOUBLE PRECISION,
    cpu_percent     DOUBLE PRECISION
);

CREATE INDEX idx_job_metrics_job ON job_metrics(job_id);
CREATE INDEX idx_job_metrics_time ON job_metrics(recorded_at DESC);

-- NOTE: If using TimescaleDB, convert to hypertable:
-- SELECT create_hypertable('job_metrics', 'recorded_at', if_not_exists => TRUE);

-- ─── Job Metric Aggregates ───────────────────────────────────────────────────

CREATE TABLE job_metric_aggregates (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    job_id                  UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    period                  VARCHAR(20) NOT NULL,
    period_start            TIMESTAMPTZ NOT NULL,
    total_runs              INTEGER NOT NULL DEFAULT 0,
    successful_runs         INTEGER NOT NULL DEFAULT 0,
    failed_runs             INTEGER NOT NULL DEFAULT 0,
    avg_duration_seconds    DOUBLE PRECISION,
    max_duration_seconds    DOUBLE PRECISION,
    min_duration_seconds    DOUBLE PRECISION,
    p95_duration_seconds    DOUBLE PRECISION,
    avg_memory_mb           DOUBLE PRECISION,
    success_rate            DOUBLE PRECISION,
    UNIQUE(job_id, period, period_start)
);

CREATE INDEX idx_metric_agg_job ON job_metric_aggregates(job_id);
CREATE INDEX idx_metric_agg_period ON job_metric_aggregates(period_start DESC);

-- ─── Data Consent (GDPR) ────────────────────────────────────────────────────

CREATE TABLE data_consents (
    id                              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    organization_id                 UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    granted_by_user_id              UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    consent_level                   VARCHAR(50) NOT NULL DEFAULT 'none',
    consent_execution_patterns      BOOLEAN NOT NULL DEFAULT false,
    consent_failure_patterns        BOOLEAN NOT NULL DEFAULT false,
    consent_performance_trends      BOOLEAN NOT NULL DEFAULT false,
    consent_schedule_patterns       BOOLEAN NOT NULL DEFAULT false,
    consent_version                 VARCHAR(20) NOT NULL DEFAULT '1.0',
    ip_address                      VARCHAR(45),
    user_agent                      TEXT,
    is_active                       BOOLEAN NOT NULL DEFAULT true,
    revoked_at                      TIMESTAMPTZ,
    data_deletion_requested_at      TIMESTAMPTZ,
    data_deleted_at                 TIMESTAMPTZ,
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at                      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_data_consents_org ON data_consents(organization_id);

-- ─── Anonymized Data Exports ─────────────────────────────────────────────────

CREATE TABLE anonymized_data_exports (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    consent_id      UUID NOT NULL REFERENCES data_consents(id) ON DELETE CASCADE,
    data_category   VARCHAR(50) NOT NULL,
    record_count    INTEGER NOT NULL,
    export_hash     VARCHAR(64) NOT NULL,
    exported_at     TIMESTAMPTZ NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- ─── Updated_at trigger function ─────────────────────────────────────────────

CREATE OR REPLACE FUNCTION update_updated_at_column()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- Apply updated_at trigger to all tables
DO $$
DECLARE
    t TEXT;
BEGIN
    FOR t IN
        SELECT tablename FROM pg_tables
        WHERE schemaname = 'public'
        AND tablename IN (
            'users', 'organizations', 'organization_members', 'api_keys',
            'servers', 'jobs', 'executions', 'alert_rules', 'alert_events',
            'notification_configs', 'data_consents', 'anonymized_data_exports'
        )
    LOOP
        EXECUTE format('
            CREATE TRIGGER set_updated_at
            BEFORE UPDATE ON %I
            FOR EACH ROW
            EXECUTE FUNCTION update_updated_at_column()', t);
    END LOOP;
END $$;
