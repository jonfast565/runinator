-- Adapters become platform-ownable so the personal operating profile, which has no organizations,
-- can still poll and receive webhooks. Rebuild the table because `org_id` was NOT NULL and the
-- alias uniqueness has to split into an organization-scoped and a platform-scoped index, the same
-- shape settings and execution profiles already use.
CREATE TABLE orchestration_adapters_scoped (
    id BLOB PRIMARY KEY,
    org_id BLOB NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    current_revision INTEGER NOT NULL,
    enabled INTEGER NOT NULL,
    endpoint_identity TEXT NOT NULL,
    has_admitted_binding INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE(endpoint_identity)
);

INSERT INTO orchestration_adapters_scoped (id, org_id, name, kind, current_revision, enabled,
    endpoint_identity, has_admitted_binding, created_at, updated_at)
SELECT id, org_id, name, kind, current_revision, enabled,
    endpoint_identity, has_admitted_binding, created_at, updated_at FROM orchestration_adapters;

DROP TABLE orchestration_adapters;
ALTER TABLE orchestration_adapters_scoped RENAME TO orchestration_adapters;

CREATE UNIQUE INDEX idx_orchestration_adapter_org_name
    ON orchestration_adapters(org_id, name) WHERE org_id IS NOT NULL;
CREATE UNIQUE INDEX idx_orchestration_adapter_platform_name
    ON orchestration_adapters(name) WHERE org_id IS NULL;
