-- Rename storage without replacing package identities, versions, artifacts, or grants.
ALTER TABLE function_artifacts RENAME TO package_artifacts;
ALTER TABLE function_packages RENAME TO code_packages;
ALTER TABLE function_versions RENAME TO package_versions;
ALTER TABLE function_exports RENAME TO package_exports;
ALTER TABLE function_aliases RENAME TO package_aliases;
ALTER TABLE function_adapter_workflows RENAME TO package_adapter_workflows;

CREATE TABLE package_resource_ownership (
    resource_type TEXT NOT NULL,
    resource_id BLOB NOT NULL,
    tenant_scope_kind TEXT NOT NULL,
    tenant_scope_id BLOB NULL,
    owner_scope_kind TEXT NOT NULL,
    owner_scope_id BLOB NULL,
    created_by BLOB NULL,
    authz_version INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (resource_type, resource_id),
    CHECK (resource_type IN ('workflow', 'pipeline', 'code_package', 'console_session', 'setting', 'execution_profile', 'orchestration_adapter', 'library_file', 'notification_policy', 'workspace')),
    CHECK (tenant_scope_kind IN ('platform', 'organization')),
    CHECK (owner_scope_kind IN ('platform', 'organization', 'team', 'user')),
    CHECK ((tenant_scope_kind = 'platform' AND tenant_scope_id IS NULL) OR (tenant_scope_kind = 'organization' AND tenant_scope_id IS NOT NULL)),
    CHECK ((owner_scope_kind = 'platform' AND owner_scope_id IS NULL) OR (owner_scope_kind <> 'platform' AND owner_scope_id IS NOT NULL)),
    CHECK (tenant_scope_kind <> 'platform' OR owner_scope_kind = 'platform')
);
INSERT INTO package_resource_ownership (resource_type, resource_id, tenant_scope_kind, tenant_scope_id, owner_scope_kind, owner_scope_id, created_by, authz_version, created_at, updated_at)
SELECT CASE WHEN resource_type = 'function_package' THEN 'code_package' ELSE resource_type END, resource_id, tenant_scope_kind, tenant_scope_id, owner_scope_kind, owner_scope_id, created_by, authz_version, created_at, updated_at FROM resource_ownership;
DROP TABLE resource_ownership;
ALTER TABLE package_resource_ownership RENAME TO resource_ownership;
CREATE INDEX idx_resource_ownership_owner ON resource_ownership(owner_scope_kind, owner_scope_id);
CREATE INDEX idx_resource_ownership_tenant ON resource_ownership(tenant_scope_kind, tenant_scope_id);

UPDATE resource_grants SET resource_type = 'code_package' WHERE resource_type = 'function_package';
UPDATE audit_log SET resource_type = 'code_package' WHERE resource_type = 'function_package';
UPDATE automation_records SET resource_type = 'code_package' WHERE resource_type = 'function_package';
UPDATE notifications SET source_resource_type = 'code_package' WHERE source_resource_type = 'function_package';
CREATE TABLE package_cutover_state (
    id INTEGER PRIMARY KEY,
    completed INTEGER NOT NULL DEFAULT 0,
    completed_at BIGINT NULL,
    CHECK (id = 1),
    CHECK (completed IN (0, 1))
);
INSERT INTO package_cutover_state (id, completed) VALUES (1, 0);

UPDATE api_keys SET action_ceiling_json = REPLACE(action_ceiling_json, '"functions:manage"', '"packages:manage"') WHERE action_ceiling_json IS NOT NULL;
UPDATE workflow_runs SET trigger_source_kind = 'package' WHERE trigger_source_kind = 'function';
UPDATE pipeline_runs SET trigger_source_kind = 'package' WHERE trigger_source_kind = 'function';
