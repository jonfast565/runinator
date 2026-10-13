-- Rename storage without replacing package identities, versions, artifacts, or grants.
ALTER TABLE function_artifacts RENAME TO package_artifacts;
ALTER TABLE function_packages RENAME TO code_packages;
ALTER TABLE function_versions RENAME TO package_versions;
ALTER TABLE function_exports RENAME TO package_exports;
ALTER TABLE function_aliases RENAME TO package_aliases;
ALTER TABLE function_adapter_workflows RENAME TO package_adapter_workflows;
ALTER TABLE code_packages ALTER COLUMN namespace DROP NOT NULL;

ALTER TABLE resource_ownership DROP CONSTRAINT resource_ownership_resource_type_check;
UPDATE resource_ownership SET resource_type = 'code_package' WHERE resource_type = 'function_package';
ALTER TABLE resource_ownership ADD CONSTRAINT resource_ownership_resource_type_check CHECK (resource_type IN ('workflow', 'pipeline', 'code_package', 'console_session', 'setting', 'execution_profile', 'orchestration_adapter', 'library_file', 'notification_policy', 'workspace'));

UPDATE resource_grants SET resource_type = 'code_package' WHERE resource_type = 'function_package';
UPDATE audit_log SET resource_type = 'code_package' WHERE resource_type = 'function_package';
UPDATE automation_records SET resource_type = 'code_package' WHERE resource_type = 'function_package';
UPDATE notifications SET source_resource_type = 'code_package' WHERE source_resource_type = 'function_package';
CREATE TABLE package_cutover_state (
    id INTEGER PRIMARY KEY,
    completed BIGINT NOT NULL DEFAULT 0,
    completed_at BIGINT NULL,
    CHECK (id = 1),
    CHECK (completed IN (0, 1))
);
INSERT INTO package_cutover_state (id, completed) VALUES (1, 0);

UPDATE api_keys SET action_ceiling_json = REPLACE(action_ceiling_json, '"functions:manage"', '"packages:manage"') WHERE action_ceiling_json IS NOT NULL;
UPDATE workflow_runs SET trigger_source_kind = 'package' WHERE trigger_source_kind = 'function';
UPDATE pipeline_runs SET trigger_source_kind = 'package' WHERE trigger_source_kind = 'function';
