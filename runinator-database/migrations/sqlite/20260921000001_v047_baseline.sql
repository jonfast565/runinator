CREATE TABLE workflows (
    id BLOB PRIMARY KEY,
    name TEXT NOT NULL,
    version INTEGER NOT NULL,
    enabled BOOL NOT NULL,
    input_schema TEXT NOT NULL,
    definition TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
, namespace TEXT NULL, org_id BLOB NULL, resource_key TEXT NULL, output_schema TEXT);
CREATE TABLE workflow_triggers (
    id BLOB PRIMARY KEY,
    workflow_id BLOB NOT NULL REFERENCES workflows(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    enabled BOOL NOT NULL,
    configuration TEXT NOT NULL DEFAULT '{}',
    next_execution INTEGER NULL,
    blackout_start INTEGER NULL,
    blackout_end INTEGER NULL,
    metadata TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE workflow_runs (
    id BLOB PRIMARY KEY,
    workflow_id BLOB NOT NULL REFERENCES workflows(id),
    workflow_snapshot TEXT NULL,
    status TEXT NOT NULL,
    active_node_id TEXT NULL,
    parameters TEXT NOT NULL,
    watch_fired BOOLEAN NOT NULL DEFAULT FALSE,
    run_metadata_json TEXT NULL,
    extra_json TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    started_at INTEGER NULL,
    finished_at INTEGER NULL,
    message TEXT NULL,
    name TEXT NULL,
    scheduler_claimed_by TEXT NULL,
    scheduler_claimed_until INTEGER NULL
, orchestration_version INTEGER NOT NULL DEFAULT 0, trigger_source_kind TEXT NULL, trigger_actor_type TEXT NULL, trigger_actor_replica_id BLOB NULL REFERENCES replicas(replica_id), trigger_actor_display_name TEXT NULL, trigger_request_host TEXT NULL, trigger_request_ip TEXT NULL, trigger_metadata TEXT NOT NULL DEFAULT '{}', pipeline_run_id BLOB NULL REFERENCES pipeline_runs(id), correlation_key TEXT NULL, state_version BIGINT NOT NULL DEFAULT 0);
CREATE TABLE workflow_trigger_firings (
    id BLOB PRIMARY KEY,
    trigger_id BLOB NOT NULL REFERENCES workflow_triggers(id) ON DELETE CASCADE,
    fire_key TEXT NOT NULL,
    workflow_run_id BLOB NULL REFERENCES workflow_runs(id),
    scheduler_id TEXT NOT NULL,
    created_at INTEGER NOT NULL, outcome TEXT NOT NULL DEFAULT 'fired',
    UNIQUE(trigger_id, fire_key)
);
CREATE TABLE catalog_items (
    id BLOB PRIMARY KEY,
    uri TEXT NOT NULL UNIQUE,
    item_type TEXT NOT NULL,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    document TEXT NOT NULL DEFAULT '{}',
    metadata TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE automation_records (
    id BLOB PRIMARY KEY,
    record_type TEXT NOT NULL,
    workflow_run_id BLOB NULL,
    external_item_id BLOB NULL,
    node_id TEXT NULL,
    provider TEXT NOT NULL DEFAULT '',
    resource_type TEXT NOT NULL DEFAULT '',
    external_id TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT '',
    title TEXT NULL,
    url TEXT NULL,
    body TEXT NULL,
    path TEXT NULL,
    prompt TEXT NULL,
    approval_type TEXT NULL,
    resolved_by TEXT NULL,
    resolved_at INTEGER NULL,
    metadata TEXT NOT NULL DEFAULT '{}',
    data TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE idempotency_keys (
    id BLOB PRIMARY KEY,
    scope TEXT NOT NULL,
    key TEXT NOT NULL,
    result TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL, owner_node_run_id BLOB NULL, claimed_at INTEGER NULL, completed_at INTEGER NULL,
    UNIQUE(scope, key)
);
CREATE TABLE notifications (
    id BLOB PRIMARY KEY,
    workflow_run_id BLOB NULL,
    workflow_node_id TEXT NULL,
    channel TEXT NOT NULL,
    severity TEXT NOT NULL DEFAULT 'info',
    title TEXT NOT NULL,
    body TEXT NULL,
    target TEXT NULL,
    metadata TEXT NOT NULL DEFAULT '{}',
    read_at INTEGER NULL,
    created_at INTEGER NOT NULL
, dedupe_key TEXT NULL, org_id BLOB NULL, source_resource_type TEXT NULL, source_resource_id BLOB NULL);
CREATE INDEX idx_notifications_unread ON notifications(read_at, created_at DESC);
CREATE INDEX idx_workflows_name ON workflows(name);
CREATE INDEX idx_workflow_runs_status ON workflow_runs(status);
CREATE INDEX idx_workflow_runs_scheduler_claim ON workflow_runs(status, scheduler_claimed_until);
CREATE INDEX idx_workflow_triggers_workflow ON workflow_triggers(workflow_id);
CREATE INDEX idx_workflow_triggers_due ON workflow_triggers(enabled, kind, next_execution);
CREATE INDEX idx_workflow_trigger_firings_trigger ON workflow_trigger_firings(trigger_id);
CREATE INDEX idx_catalog_items_type ON catalog_items(item_type);
CREATE INDEX idx_automation_records_type ON automation_records(record_type);
CREATE INDEX idx_automation_records_workflow_run ON automation_records(workflow_run_id);
CREATE INDEX idx_automation_records_external_item ON automation_records(external_item_id);
CREATE TABLE replicas (
    replica_id BLOB PRIMARY KEY,
    replica_type TEXT NOT NULL,
    instance_id TEXT NOT NULL,
    runtime_id TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'live',
    display_name TEXT NULL,
    host TEXT NULL,
    port INTEGER NULL,
    base_path TEXT NULL,
    observed_ip TEXT NULL,
    attributes TEXT NOT NULL DEFAULT '{}',
    first_seen_at INTEGER NOT NULL,
    last_heartbeat_at INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL,
    offline_at INTEGER NULL, version TEXT NULL, registered_by_principal_id BLOB NULL, registered_by_kind TEXT NULL, registered_by_org_id BLOB NULL, kicked_at INTEGER NULL,
    UNIQUE(instance_id, runtime_id)
);
CREATE TABLE replica_provider_registrations (
    replica_id BLOB NOT NULL REFERENCES replicas(replica_id) ON DELETE CASCADE,
    provider_name TEXT NOT NULL,
    provider_json TEXT NOT NULL DEFAULT '{}',
    first_registered_at INTEGER NOT NULL,
    last_registered_at INTEGER NOT NULL,
    last_heartbeat_at INTEGER NOT NULL,
    PRIMARY KEY (replica_id, provider_name)
);
CREATE INDEX idx_replicas_type_status ON replicas(replica_type, status, last_heartbeat_at);
CREATE INDEX idx_replicas_instance ON replicas(instance_id, runtime_id);
CREATE INDEX idx_replica_provider_registrations_replica ON replica_provider_registrations(replica_id);
CREATE TABLE gates (
    id BLOB PRIMARY KEY,
    workflow_run_id BLOB NOT NULL,
    node_id TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL DEFAULT 'manual',
    status TEXT NOT NULL DEFAULT 'pending',
    label TEXT NULL,
    reason TEXT NULL,
    resolved_by TEXT NULL,
    resolved_at INTEGER NULL,
    metadata TEXT NOT NULL DEFAULT '{}',
    data TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX idx_gates_workflow_run ON gates(workflow_run_id);
CREATE INDEX idx_gates_status ON gates(status);
CREATE TABLE users (
    id BLOB PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    email TEXT NULL,
    disabled BOOL NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE user_identities (
    id BLOB PRIMARY KEY,
    user_id BLOB NOT NULL,
    provider TEXT NOT NULL,
    subject TEXT NOT NULL,
    password_hash TEXT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (provider, subject)
);
CREATE INDEX idx_user_identities_user ON user_identities(user_id);
CREATE TABLE auth_sessions (
    id BLOB PRIMARY KEY,
    user_id BLOB NOT NULL,
    refresh_token_hash TEXT NOT NULL UNIQUE,
    expires_at INTEGER NOT NULL,
    revoked BOOL NOT NULL,
    created_at INTEGER NOT NULL
, refresh_count INTEGER NOT NULL DEFAULT 0, last_seen_at INTEGER NOT NULL DEFAULT 0, user_agent TEXT NULL, ip_address TEXT NULL);
CREATE INDEX idx_auth_sessions_user ON auth_sessions(user_id);
CREATE TABLE resource_grants (
    id BLOB PRIMARY KEY,
    resource_type TEXT NOT NULL,
    resource_id BLOB NOT NULL,
    principal_type TEXT NOT NULL,
    principal_id BLOB NOT NULL,
    permission TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (resource_type, resource_id, principal_type, principal_id)
);
CREATE INDEX idx_resource_grants_resource ON resource_grants(resource_type, resource_id);
CREATE INDEX idx_resource_grants_principal ON resource_grants(principal_type, principal_id);
CREATE TABLE dead_letters (
    id BLOB PRIMARY KEY,
    channel TEXT NOT NULL,
    event_id BLOB NULL,
    dedupe_key TEXT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    error TEXT NOT NULL DEFAULT '',
    payload TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL
);
CREATE INDEX idx_dead_letters_channel ON dead_letters(channel);
CREATE INDEX idx_dead_letters_created ON dead_letters(created_at);
CREATE TABLE audit_log (
    id BLOB PRIMARY KEY,
    actor_id BLOB NULL,
    actor_kind TEXT NOT NULL DEFAULT 'unknown',
    action TEXT NOT NULL,
    resource_type TEXT NULL,
    resource_id BLOB NULL,
    outcome TEXT NOT NULL DEFAULT 'success',
    detail TEXT NULL,
    metadata TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL
);
CREATE INDEX idx_audit_log_actor ON audit_log(actor_id);
CREATE INDEX idx_audit_log_action ON audit_log(action);
CREATE INDEX idx_audit_log_created ON audit_log(created_at);
CREATE TABLE archive_marks (
    id BLOB PRIMARY KEY,
    table_name TEXT NOT NULL,
    primary_key TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    eligible_before INTEGER NOT NULL,
    archive_day TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'marked',
    claimed_by TEXT NULL,
    claimed_until INTEGER NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    last_error TEXT NULL,
    marked_at INTEGER NOT NULL,
    archived_at INTEGER NULL,
    UNIQUE(table_name, primary_key)
);
CREATE INDEX idx_archive_marks_claim ON archive_marks(status, archive_day, claimed_until);
CREATE INDEX idx_archive_marks_table_status ON archive_marks(table_name, status);
CREATE TABLE organizations (
    id BLOB PRIMARY KEY,
    name TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    disabled BOOL NOT NULL,
    max_nodes_json TEXT NOT NULL DEFAULT '{}',
    max_monthly_cents INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX idx_workflows_org ON workflows(org_id);
CREATE TABLE org_usage_ledger (
    id BLOB PRIMARY KEY,
    org_id BLOB NOT NULL,
    backend TEXT NOT NULL,
    kind TEXT NOT NULL,
    node_count INTEGER NOT NULL,
    sampled_at INTEGER NOT NULL
);
CREATE INDEX idx_org_usage_org_time ON org_usage_ledger(org_id, sampled_at);
CREATE TABLE org_resource_groups (
    org_id BLOB NOT NULL,
    backend TEXT NOT NULL,
    kind TEXT NOT NULL,
    desired INTEGER NOT NULL,
    dedicated BOOL NOT NULL DEFAULT 1,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (org_id, backend, kind)
);
CREATE TABLE replica_samples (
    id BLOB PRIMARY KEY,
    replica_id BLOB NOT NULL REFERENCES replicas(replica_id) ON DELETE CASCADE,
    sampled_at INTEGER NOT NULL,
    data TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX idx_replica_samples_replica ON replica_samples(replica_id, sampled_at);
CREATE UNIQUE INDEX idx_org_usage_unique
    ON org_usage_ledger(org_id, backend, kind, sampled_at);
CREATE TABLE pipelines (
    id BLOB PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NULL,
    workflow_ids TEXT NOT NULL DEFAULT '[]',
    defaults TEXT NOT NULL DEFAULT '{}',
    metadata TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
, org_id BLOB NULL, member_failure_modes TEXT NULL, graph TEXT NOT NULL DEFAULT '{"version":0,"members":[],"links":[],"joins":{}}', concurrency TEXT NOT NULL DEFAULT '{"max_concurrent_runs":0,"on_conflict":"allow"}', resource_key TEXT NULL, namespace TEXT NULL, enabled INTEGER NOT NULL DEFAULT 1);
CREATE INDEX idx_pipelines_org ON pipelines(org_id);
CREATE TABLE pipeline_triggers (
    id BLOB PRIMARY KEY,
    pipeline_id BLOB NOT NULL REFERENCES pipelines(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    enabled BOOL NOT NULL,
    configuration TEXT NOT NULL DEFAULT '{}',
    next_execution INTEGER NULL,
    blackout_start INTEGER NULL,
    blackout_end INTEGER NULL,
    metadata TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE pipeline_runs (
    id BLOB PRIMARY KEY,
    pipeline_id BLOB NOT NULL REFERENCES pipelines(id),
    pipeline_snapshot TEXT NULL,
    status TEXT NOT NULL,
    parameters TEXT NOT NULL DEFAULT '{}',
    state TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    started_at INTEGER NULL,
    finished_at INTEGER NULL,
    message TEXT NULL,
    trigger_source_kind TEXT NULL,
    trigger_actor_type TEXT NULL,
    trigger_actor_replica_id BLOB NULL,
    trigger_actor_display_name TEXT NULL,
    trigger_metadata TEXT NOT NULL DEFAULT '{}'
, orchestration_binding_id BLOB NULL, execution_epoch INTEGER NULL, start_member TEXT NULL);
CREATE TABLE pipeline_trigger_firings (
    id BLOB PRIMARY KEY,
    trigger_id BLOB NOT NULL REFERENCES pipeline_triggers(id) ON DELETE CASCADE,
    fire_key TEXT NOT NULL,
    pipeline_run_id BLOB NULL REFERENCES pipeline_runs(id),
    scheduler_id TEXT NOT NULL,
    created_at INTEGER NOT NULL, outcome TEXT NOT NULL DEFAULT 'fired',
    UNIQUE(trigger_id, fire_key)
);
CREATE INDEX idx_pipeline_runs_status ON pipeline_runs(status);
CREATE INDEX idx_pipeline_triggers_due ON pipeline_triggers(enabled, kind, next_execution);
CREATE INDEX idx_workflow_runs_pipeline_run ON workflow_runs(pipeline_run_id);
CREATE INDEX idx_workflow_runs_correlation ON workflow_runs(workflow_id, correlation_key);
CREATE TABLE notification_policies (
    id BLOB PRIMARY KEY,
    workflow_id BLOB NULL REFERENCES workflows(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    event TEXT NOT NULL,
    severity TEXT NOT NULL DEFAULT 'warning',
    channel TEXT NOT NULL DEFAULT 'in_app',
    target TEXT NULL,
    threshold_seconds INTEGER NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    managed_by TEXT NULL,
    configuration TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
, org_id BLOB NULL, provider TEXT NULL, provider_function TEXT NULL, interactive INTEGER NOT NULL DEFAULT 0);
CREATE INDEX idx_notification_policies_lookup
    ON notification_policies(enabled, event, workflow_id);
CREATE TABLE notification_deliveries (
    id BLOB PRIMARY KEY,
    notification_id BLOB NOT NULL REFERENCES notifications(id) ON DELETE CASCADE,
    policy_id BLOB NULL,
    channel TEXT NOT NULL,
    target TEXT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    attempts INTEGER NOT NULL DEFAULT 0,
    last_error TEXT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
, dedupe_key TEXT NULL, command_json TEXT NULL, published_at INTEGER NULL, claimed_by TEXT NULL, claimed_until INTEGER NULL, workflow_run_id TEXT NULL, response_json TEXT NULL, provider TEXT NULL, provider_function TEXT NULL);
CREATE INDEX idx_notification_deliveries_status
    ON notification_deliveries(status, created_at);
CREATE TABLE freeze_windows (
    id BLOB PRIMARY KEY,
    org_id BLOB NULL,
    workflow_id BLOB NULL REFERENCES workflows(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    reason TEXT NULL,
    starts_at INTEGER NOT NULL,
    ends_at INTEGER NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
, schedule TEXT NULL);
CREATE INDEX idx_freeze_windows_active
    ON freeze_windows(enabled, starts_at, ends_at);
CREATE TABLE workflow_revisions (
    id BLOB PRIMARY KEY,
    workflow_id BLOB NOT NULL REFERENCES workflows(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    version TEXT NOT NULL,
    name TEXT NOT NULL,
    definition TEXT NOT NULL,
    input_schema TEXT NOT NULL,
    source TEXT NOT NULL DEFAULT 'api',
    actor_id BLOB NULL,
    actor_kind TEXT NOT NULL DEFAULT 'unknown',
    note TEXT NULL,
    created_at INTEGER NOT NULL
, digest TEXT NOT NULL DEFAULT '', output_schema TEXT);
CREATE UNIQUE INDEX idx_workflow_revisions_seq
    ON workflow_revisions(workflow_id, revision);
CREATE INDEX idx_workflow_revisions_created
    ON workflow_revisions(workflow_id, created_at);
CREATE TABLE workflow_cooldowns (
    name TEXT PRIMARY KEY,
    last_run_at BIGINT NOT NULL
);
CREATE TABLE agent_enrollment_tokens (
    token_id TEXT PRIMARY KEY,
    sealed_secret BLOB NOT NULL,
    org_id BLOB NULL,
    labels_json TEXT NOT NULL,
    service_url TEXT NOT NULL,
    spki_pin TEXT NULL,
    expires_at INTEGER NOT NULL,
    consumed_at INTEGER NULL,
    issued_by BLOB NULL,
    created_at INTEGER NOT NULL
, permanent INTEGER NOT NULL DEFAULT 0);
CREATE INDEX idx_agent_enrollment_tokens_expiry ON agent_enrollment_tokens(expires_at, consumed_at);
CREATE TABLE agent_directives (
    directive_id BLOB PRIMARY KEY,
    replica_id BLOB NOT NULL REFERENCES replicas(replica_id) ON DELETE CASCADE,
    kind_json TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'pending',
    issued_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    published_at INTEGER NULL,
    completed_at INTEGER NULL,
    payload_json TEXT NOT NULL DEFAULT 'null',
    message TEXT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    claimed_at INTEGER NULL,
    claimed_by_runtime_id TEXT NULL
);
CREATE INDEX idx_agent_directives_due ON agent_directives(state, expires_at, claimed_at);
CREATE INDEX idx_agent_directives_replica ON agent_directives(replica_id, issued_at DESC);
CREATE INDEX idx_workflow_trigger_firings_archive ON workflow_trigger_firings(created_at, id);
CREATE INDEX idx_pipeline_runs_archive ON pipeline_runs(status, created_at);
CREATE INDEX idx_pipeline_trigger_firings_archive ON pipeline_trigger_firings(created_at, id);
CREATE INDEX idx_notification_deliveries_archive ON notification_deliveries(status, created_at);
CREATE INDEX idx_automation_records_archive ON automation_records(created_at, resolved_at);
CREATE INDEX idx_gates_archive ON gates(created_at, resolved_at);
CREATE INDEX idx_org_usage_archive ON org_usage_ledger(sampled_at, id);
CREATE INDEX idx_workflow_revisions_archive ON workflow_revisions(created_at, workflow_id);
CREATE INDEX idx_agent_directives_archive ON agent_directives(state, completed_at, issued_at);
CREATE INDEX idx_archive_marks_completed ON archive_marks(status, archived_at);
CREATE INDEX idx_auth_sessions_expiry ON auth_sessions(expires_at, revoked);
CREATE INDEX idx_workflow_cooldowns_retention ON workflow_cooldowns(last_run_at);
CREATE INDEX idx_workflow_trigger_firings_run
    ON workflow_trigger_firings(workflow_run_id);
CREATE INDEX idx_freeze_windows_workflow ON freeze_windows(workflow_id);
CREATE INDEX idx_notification_policies_workflow ON notification_policies(workflow_id);
CREATE INDEX idx_workflow_runs_trigger_actor
    ON workflow_runs(trigger_actor_replica_id);
CREATE INDEX idx_notification_deliveries_notification
    ON notification_deliveries(notification_id);
CREATE INDEX idx_pipeline_runs_pipeline ON pipeline_runs(pipeline_id);
CREATE INDEX idx_pipeline_triggers_pipeline ON pipeline_triggers(pipeline_id);
CREATE INDEX idx_pipeline_trigger_firings_run
    ON pipeline_trigger_firings(pipeline_run_id);
CREATE TABLE workflow_mutexes (
    name TEXT PRIMARY KEY,
    holder_run_id BLOB NULL REFERENCES workflow_runs(id) ON DELETE SET NULL,
    holder_continuation_id BLOB NULL,
    acquired_at BIGINT NULL,
    hold_deadline BIGINT NULL,
    overdue_at BIGINT NULL,
    updated_at BIGINT NOT NULL
);
CREATE INDEX idx_workflow_mutexes_holder
    ON workflow_mutexes(holder_run_id);
CREATE TABLE workflow_run_frames (
    workflow_run_id BLOB NOT NULL REFERENCES workflow_runs(id) ON DELETE CASCADE,
    frame_kind TEXT NOT NULL,
    frame_json TEXT NOT NULL,
    PRIMARY KEY (workflow_run_id, frame_kind)
);
CREATE TABLE workflow_run_cursors (
    workflow_run_id BLOB NOT NULL REFERENCES workflow_runs(id) ON DELETE CASCADE,
    cursor_id BLOB NOT NULL,
    position INTEGER NOT NULL,
    node_id TEXT NOT NULL,
    forked_by TEXT NULL,
    suspended_by BLOB NULL,
    suspended_seconds INTEGER NOT NULL DEFAULT 0,
    last_output_json TEXT NULL,
    PRIMARY KEY (workflow_run_id, cursor_id),
    UNIQUE (workflow_run_id, position)
);
CREATE INDEX idx_workflow_run_cursors_node ON workflow_run_cursors(workflow_run_id, node_id);
CREATE TABLE workflow_cursor_frames (
    workflow_run_id BLOB NOT NULL,
    cursor_id BLOB NOT NULL,
    frame_kind TEXT NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    node_id TEXT NULL,
    frame_json TEXT NOT NULL,
    PRIMARY KEY (workflow_run_id, cursor_id, frame_kind, position),
    FOREIGN KEY (workflow_run_id, cursor_id)
        REFERENCES workflow_run_cursors(workflow_run_id, cursor_id) ON DELETE CASCADE
);
CREATE INDEX idx_workflow_cursor_frames_kind
    ON workflow_cursor_frames(workflow_run_id, frame_kind, node_id);
CREATE TABLE workflow_run_event_sources (
    workflow_run_id BLOB NOT NULL REFERENCES workflow_runs(id) ON DELETE CASCADE,
    node_id TEXT NOT NULL,
    pending_event_json TEXT NULL,
    PRIMARY KEY (workflow_run_id, node_id)
);
CREATE TABLE workflow_run_pending_interrupts (
    workflow_run_id BLOB NOT NULL REFERENCES workflow_runs(id) ON DELETE CASCADE,
    interrupt_id BLOB NOT NULL,
    source TEXT NOT NULL,
    payload_json TEXT NULL,
    cursor_id BLOB NULL,
    requested_at INTEGER NOT NULL,
    PRIMARY KEY (workflow_run_id, interrupt_id)
);
CREATE INDEX idx_workflow_run_pending_interrupts_target
    ON workflow_run_pending_interrupts(workflow_run_id, cursor_id, requested_at);
CREATE TABLE function_artifacts (
    digest TEXT PRIMARY KEY,
    size_bytes INTEGER NOT NULL,
    uri TEXT NOT NULL,
    media_type TEXT NOT NULL DEFAULT 'application/zip',
    created_at INTEGER NOT NULL
);
CREATE TABLE function_packages (
    id BLOB PRIMARY KEY,
    org_id BLOB NULL,
    namespace TEXT NULL,
    name TEXT NOT NULL,
    identity_key TEXT NOT NULL,
    description TEXT NULL,
    latest_version INTEGER NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
, archived_at INTEGER NULL);
CREATE UNIQUE INDEX idx_function_packages_identity
    ON function_packages(identity_key);
CREATE INDEX idx_function_packages_org ON function_packages(org_id);
CREATE TABLE function_versions (
    id BLOB PRIMARY KEY,
    package_id BLOB NOT NULL REFERENCES function_packages(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    artifact_digest TEXT NOT NULL REFERENCES function_artifacts(digest),
    manifest TEXT NOT NULL DEFAULT '{}',
    runtime TEXT NOT NULL DEFAULT '{}',
    published_by BLOB NULL,
    created_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX idx_function_versions_seq
    ON function_versions(package_id, version);
CREATE INDEX idx_function_versions_artifact
    ON function_versions(artifact_digest);
CREATE TABLE function_exports (
    id BLOB PRIMARY KEY,
    version_id BLOB NOT NULL REFERENCES function_versions(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    handler TEXT NOT NULL,
    description TEXT NULL,
    input TEXT NOT NULL DEFAULT '[]',
    output TEXT NOT NULL DEFAULT '[]',
    limits TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX idx_function_exports_name
    ON function_exports(version_id, name);
CREATE TABLE function_aliases (
    id BLOB PRIMARY KEY,
    package_id BLOB NOT NULL REFERENCES function_packages(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    version_id BLOB NOT NULL REFERENCES function_versions(id),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX idx_function_aliases_name
    ON function_aliases(package_id, name);
CREATE INDEX idx_function_aliases_version
    ON function_aliases(version_id);
CREATE TABLE function_adapter_workflows (
    id BLOB PRIMARY KEY,
    export_id BLOB NOT NULL REFERENCES function_exports(id) ON DELETE CASCADE,
    workflow_id BLOB NOT NULL REFERENCES workflows(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX idx_function_adapter_export
    ON function_adapter_workflows(export_id);
CREATE INDEX idx_function_adapter_workflow
    ON function_adapter_workflows(workflow_id);
CREATE TABLE console_sessions (
    id BLOB PRIMARY KEY,
    org_id BLOB NULL,
    name TEXT NOT NULL,
    created_by BLOB NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX idx_console_sessions_org ON console_sessions(org_id);
CREATE INDEX idx_console_sessions_created_by ON console_sessions(created_by);
CREATE TABLE console_cells (
    id BLOB PRIMARY KEY,
    session_id BLOB NOT NULL REFERENCES console_sessions(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    label TEXT NULL,
    source TEXT NOT NULL,
    kind TEXT NULL,
    status TEXT NOT NULL,
    -- the value the cell produced, and the error if it failed. both nullable: a cell that has never
    -- been run has neither.
    result TEXT NULL,
    error TEXT NULL,
    -- set only for a cell that became a scratch workflow, which is what links it to its run.
    workflow_run_id BLOB NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX idx_console_cells_session ON console_cells(session_id, position);
CREATE INDEX idx_console_cells_run ON console_cells(workflow_run_id);
CREATE TABLE console_bindings (
    id BLOB PRIMARY KEY,
    session_id BLOB NOT NULL REFERENCES console_sessions(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    cell_id BLOB NULL,
    value TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX idx_console_bindings_name
    ON console_bindings(session_id, name);
CREATE INDEX idx_console_bindings_cell ON console_bindings(cell_id);
CREATE INDEX idx_function_packages_archived ON function_packages(archived_at);
CREATE TABLE pipeline_member_attempts (
    id BLOB PRIMARY KEY,
    pipeline_run_id BLOB NOT NULL REFERENCES pipeline_runs(id) ON DELETE CASCADE,
    member_key TEXT NOT NULL,
    workflow_id BLOB NOT NULL,
    attempt INTEGER NOT NULL,
    workflow_run_id BLOB NULL REFERENCES workflow_runs(id),
    status TEXT NOT NULL,
    parameters TEXT NOT NULL DEFAULT '{}',
    result TEXT NOT NULL DEFAULT 'null',
    message TEXT NULL,
    created_at INTEGER NOT NULL,
    started_at INTEGER NULL,
    finished_at INTEGER NULL,
    UNIQUE (pipeline_run_id, member_key, attempt),
    UNIQUE (workflow_run_id)
);
CREATE INDEX idx_pipeline_member_attempts_run ON pipeline_member_attempts(pipeline_run_id, member_key, attempt);
CREATE TABLE role_assignments (
    principal_kind TEXT NOT NULL,
    principal_id BLOB NOT NULL,
    scope_key TEXT NOT NULL,
    role TEXT NOT NULL,
    created_by BLOB NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (principal_kind IN ('user', 'service')),
    CHECK (scope_key = 'platform' OR scope_key LIKE 'organization:%' OR scope_key LIKE 'team:%'),
    CHECK ((scope_key = 'platform' AND role IN ('member', 'auditor', 'operator', 'admin'))
        OR (scope_key <> 'platform' AND role IN ('member', 'operator', 'admin', 'owner'))),
    PRIMARY KEY (principal_kind, principal_id, scope_key)
);
CREATE INDEX idx_role_assignments_principal ON role_assignments(principal_kind, principal_id);
CREATE INDEX idx_role_assignments_scope ON role_assignments(scope_key);
CREATE TABLE service_accounts (
    id BLOB PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    disabled BOOL NOT NULL,
    created_by BLOB NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE api_keys (
    id BLOB PRIMARY KEY,
    name TEXT NOT NULL,
    principal_kind TEXT NOT NULL,
    principal_id BLOB NOT NULL,
    system_role TEXT NULL,
    org_id BLOB NULL,
    action_ceiling_json TEXT NULL,
    key_prefix TEXT NOT NULL UNIQUE,
    key_hash TEXT NOT NULL,
    last_used_at INTEGER NULL,
    expires_at INTEGER NULL,
    disabled BOOL NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX idx_api_keys_principal ON api_keys(principal_kind, principal_id);
CREATE TABLE workflow_vm_modules (
    workflow_run_id BLOB PRIMARY KEY REFERENCES workflow_runs(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    module_json TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TABLE workflow_continuations (
    id BLOB PRIMARY KEY,
    workflow_run_id BLOB NOT NULL REFERENCES workflow_runs(id) ON DELETE CASCADE,
    module_version INTEGER NOT NULL,
    continuation_json TEXT NOT NULL,
    status TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 0,
    ready_at INTEGER NULL,
    claimed_by TEXT NULL,
    claimed_until INTEGER NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX idx_workflow_continuations_runnable
    ON workflow_continuations(status, ready_at, id);
CREATE INDEX idx_workflow_continuations_run
    ON workflow_continuations(workflow_run_id, created_at);
CREATE TABLE workflow_effects (
    id BLOB PRIMARY KEY,
    version INTEGER NOT NULL,
    continuation_id BLOB NOT NULL REFERENCES workflow_continuations(id) ON DELETE CASCADE,
    sequence INTEGER NOT NULL,
    attempt INTEGER NOT NULL DEFAULT 0,
    request_json TEXT NOT NULL,
    status TEXT NOT NULL,
    result_json TEXT NULL,
    message TEXT NULL,
    idempotency_key TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    finished_at INTEGER NULL, current_executor_replica_id BLOB NULL, last_executor_replica_id BLOB NULL,
    UNIQUE(continuation_id, sequence)
);
CREATE INDEX idx_workflow_effects_pending
    ON workflow_effects(status, created_at, id);
CREATE TABLE workflow_effect_output_events (
    event_id BLOB PRIMARY KEY,
    effect_id BLOB NOT NULL REFERENCES workflow_effects(id) ON DELETE CASCADE,
    attempt INTEGER NOT NULL,
    output_json TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE INDEX idx_workflow_effect_output_effect
    ON workflow_effect_output_events(effect_id, created_at, event_id);
CREATE TABLE workflow_effect_dispatches (
    id BLOB PRIMARY KEY,
    effect_id BLOB NOT NULL REFERENCES workflow_effects(id) ON DELETE CASCADE,
    dedupe_key TEXT NOT NULL UNIQUE,
    command_json TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    published_at INTEGER NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    last_error TEXT NULL,
    claimed_by TEXT NULL,
    claimed_until INTEGER NULL
, available_at INTEGER NOT NULL DEFAULT 0);
CREATE INDEX idx_workflow_effect_dispatches_effect
    ON workflow_effect_dispatches(effect_id);
CREATE TABLE workflow_journal_entries (
    id BLOB PRIMARY KEY,
    version INTEGER NOT NULL,
    workflow_run_id BLOB NOT NULL REFERENCES workflow_runs(id) ON DELETE CASCADE,
    sequence INTEGER NOT NULL,
    continuation_id BLOB NULL REFERENCES workflow_continuations(id) ON DELETE SET NULL,
    effect_id BLOB NULL REFERENCES workflow_effects(id) ON DELETE SET NULL,
    entry_json TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE(workflow_run_id, sequence)
);
CREATE INDEX idx_workflow_journal_entries_run
    ON workflow_journal_entries(workflow_run_id, sequence);
CREATE INDEX idx_workflow_journal_entries_continuation
    ON workflow_journal_entries(continuation_id);
CREATE INDEX idx_workflow_journal_entries_effect
    ON workflow_journal_entries(effect_id);
CREATE UNIQUE INDEX idx_notification_deliveries_dedupe
    ON notification_deliveries(dedupe_key) WHERE dedupe_key IS NOT NULL;
CREATE INDEX idx_notification_deliveries_claim
    ON notification_deliveries(published_at, claimed_until, updated_at);
CREATE INDEX idx_workflow_effects_current_executor
    ON workflow_effects(current_executor_replica_id);
CREATE TABLE console_functions (
    id BLOB PRIMARY KEY,
    session_id BLOB NOT NULL REFERENCES console_sessions(id) ON DELETE CASCADE,
    cell_id BLOB NOT NULL REFERENCES console_cells(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    is_task BOOLEAN NOT NULL,
    source TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX idx_console_functions_name
    ON console_functions(session_id, name);
CREATE INDEX idx_console_functions_cell ON console_functions(cell_id);
CREATE INDEX idx_workflows_resource_key ON workflows(resource_key);
CREATE INDEX idx_pipelines_resource_key ON pipelines(resource_key);
CREATE TABLE pipeline_revisions (
    id BLOB PRIMARY KEY,
    pipeline_id BLOB NOT NULL REFERENCES pipelines(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    digest TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT NULL,
    graph TEXT NOT NULL,
    concurrency TEXT NOT NULL,
    defaults TEXT NOT NULL,
    metadata TEXT NOT NULL,
    source TEXT NOT NULL DEFAULT 'api',
    actor_id BLOB NULL,
    actor_kind TEXT NOT NULL DEFAULT 'unknown',
    note TEXT NULL,
    created_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX idx_pipeline_revisions_seq
    ON pipeline_revisions(pipeline_id, revision);
CREATE INDEX idx_pipeline_revisions_created
    ON pipeline_revisions(pipeline_id, created_at);
CREATE INDEX idx_workflow_effect_dispatches_pending
    ON workflow_effect_dispatches(published_at, available_at, created_at, id);
CREATE TABLE workflow_files (
    id BLOB PRIMARY KEY,
    scope TEXT NOT NULL,
    org_id BLOB NULL,
    owner_id BLOB NULL,
    workflow_run_id BLOB NULL REFERENCES workflow_runs(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    name TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    uri TEXT NOT NULL,
    revision INTEGER NOT NULL DEFAULT 1,
    is_current INTEGER NOT NULL DEFAULT 1,
    archived INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE INDEX idx_workflow_files_library
    ON workflow_files(scope, org_id, path, is_current, archived);
CREATE INDEX idx_workflow_files_run
    ON workflow_files(workflow_run_id, id);
CREATE TABLE workflow_timer_interrupts (
    workflow_run_id BLOB NOT NULL REFERENCES workflow_runs(id) ON DELETE CASCADE,
    timer_id TEXT NOT NULL,
    interval_seconds INTEGER NOT NULL CHECK (interval_seconds > 0),
    next_due_at INTEGER NOT NULL,
    PRIMARY KEY (workflow_run_id, timer_id)
);
CREATE INDEX idx_workflow_timer_interrupts_due
    ON workflow_timer_interrupts(next_due_at, workflow_run_id, timer_id);
CREATE TABLE ingress_admissions (
    id BLOB PRIMARY KEY,
    org_scope TEXT NOT NULL,
    scope TEXT NOT NULL,
    correlation_key TEXT NOT NULL,
    generation INTEGER NOT NULL,
    workflow_id BLOB NULL,
    pipeline_id BLOB NULL,
    status TEXT NOT NULL,
    workflow_run_id BLOB NULL,
    pipeline_run_id BLOB NULL,
    policy TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(workflow_id) REFERENCES workflows(id) ON DELETE CASCADE,
    FOREIGN KEY(pipeline_id) REFERENCES pipelines(id) ON DELETE CASCADE,
    CHECK ((workflow_id IS NOT NULL) <> (pipeline_id IS NOT NULL)),
    UNIQUE(org_scope, scope, correlation_key)
);
CREATE INDEX idx_ingress_admissions_workflow ON ingress_admissions(workflow_id);
CREATE INDEX idx_ingress_admissions_pipeline ON ingress_admissions(pipeline_id);
CREATE TABLE ingress_events (
    id BLOB PRIMARY KEY,
    admission_id BLOB NOT NULL,
    sequence INTEGER NOT NULL,
    generation INTEGER NOT NULL,
    source TEXT NOT NULL,
    event_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    correlation_key TEXT NOT NULL,
    payload TEXT NOT NULL,
    occurred_at INTEGER NULL,
    received_at INTEGER NOT NULL,
    disposition TEXT NOT NULL,
    queue_state TEXT NOT NULL,
    claim_token BLOB NULL,
    promoted_generation INTEGER NULL,
    workflow_run_id BLOB NULL,
    pipeline_run_id BLOB NULL, provenance TEXT NOT NULL DEFAULT '{}',
    FOREIGN KEY(admission_id) REFERENCES ingress_admissions(id) ON DELETE CASCADE,
    UNIQUE(admission_id, source, event_id),
    UNIQUE(admission_id, sequence)
);
CREATE INDEX idx_ingress_events_fifo ON ingress_events(admission_id, queue_state, sequence);
CREATE TABLE workspace_leases (
    id BLOB PRIMARY KEY,
    admission_id BLOB NOT NULL,
    generation INTEGER NOT NULL,
    scope TEXT NOT NULL,
    attempt INTEGER NOT NULL,
    worker_instance_id TEXT NOT NULL,
    worker_replica_id BLOB NULL,
    local_key TEXT NOT NULL,
    requirements TEXT NOT NULL,
    status TEXT NOT NULL,
    version INTEGER NOT NULL,
    leased_until INTEGER NOT NULL,
    unavailable_since INTEGER NULL,
    evidence TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL, abandonment_notified_at INTEGER NULL,
    FOREIGN KEY(admission_id) REFERENCES ingress_admissions(id) ON DELETE CASCADE,
    UNIQUE(admission_id, generation, scope, attempt)
);
CREATE INDEX idx_workspace_leases_worker ON workspace_leases(worker_instance_id, status);
CREATE INDEX idx_workspace_leases_expiry ON workspace_leases(status, leased_until);
CREATE UNIQUE INDEX idx_pipeline_runs_orchestration
    ON pipeline_runs(orchestration_binding_id, execution_epoch);
CREATE TABLE orchestration_bindings (
    id BLOB PRIMARY KEY,
    admission_id BLOB NOT NULL,
    generation INTEGER NOT NULL,
    pipeline_revision INTEGER NOT NULL,
    pipeline_digest TEXT NOT NULL,
    policy TEXT NOT NULL,
    status TEXT NOT NULL,
    current_phase TEXT NULL,
    current_attempt INTEGER NOT NULL DEFAULT 0,
    current_epoch INTEGER NOT NULL DEFAULT 0,
    restart_member TEXT NULL,
    resume_existing_epoch INTEGER NOT NULL DEFAULT 0,
    subject_revision TEXT NULL,
    resources TEXT NOT NULL DEFAULT 'null',
    budgets TEXT NOT NULL DEFAULT '{}',
    last_reduced_sequence INTEGER NOT NULL DEFAULT 0,
    version INTEGER NOT NULL DEFAULT 0,
    reducer_lease_owner TEXT NULL,
    reducer_leased_until INTEGER NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    finished_at INTEGER NULL, adapter_id BLOB NULL, adapter_revision INTEGER NULL,
    FOREIGN KEY(admission_id) REFERENCES ingress_admissions(id) ON DELETE CASCADE,
    UNIQUE(admission_id, generation)
);
CREATE INDEX idx_orchestration_bindings_claim
    ON orchestration_bindings(status, reducer_leased_until, updated_at);
CREATE TABLE orchestration_epochs (
    id BLOB PRIMARY KEY,
    binding_id BLOB NOT NULL,
    epoch INTEGER NOT NULL,
    pipeline_run_id BLOB NULL,
    start_member TEXT NULL,
    parameters TEXT NOT NULL,
    status TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    started_at INTEGER NULL,
    finished_at INTEGER NULL,
    FOREIGN KEY(binding_id) REFERENCES orchestration_bindings(id) ON DELETE CASCADE,
    FOREIGN KEY(pipeline_run_id) REFERENCES pipeline_runs(id),
    UNIQUE(binding_id, epoch),
    UNIQUE(pipeline_run_id)
);
CREATE TABLE orchestration_event_reductions (
    id BLOB PRIMARY KEY,
    binding_id BLOB NOT NULL,
    inbox_event_id BLOB NOT NULL,
    sequence INTEGER NOT NULL,
    matched_intents TEXT NOT NULL,
    winner TEXT NULL,
    suppressed_intents TEXT NOT NULL,
    binding_version INTEGER NOT NULL,
    disposition TEXT NOT NULL,
    detail TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    FOREIGN KEY(binding_id) REFERENCES orchestration_bindings(id) ON DELETE CASCADE,
    FOREIGN KEY(inbox_event_id) REFERENCES ingress_events(id) ON DELETE CASCADE,
    UNIQUE(inbox_event_id),
    UNIQUE(binding_id, sequence)
);
CREATE TABLE orchestration_pending_intents (
    id BLOB PRIMARY KEY,
    binding_id BLOB NOT NULL,
    intent TEXT NOT NULL,
    priority INTEGER NOT NULL,
    source_event_ids TEXT NOT NULL,
    latest_payload TEXT NOT NULL,
    wake_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(binding_id) REFERENCES orchestration_bindings(id) ON DELETE CASCADE,
    UNIQUE(binding_id, intent)
);
CREATE INDEX idx_orchestration_pending_wake
    ON orchestration_pending_intents(wake_at);
CREATE TABLE orchestration_commands (
    id BLOB PRIMARY KEY,
    binding_id BLOB NOT NULL,
    epoch INTEGER NOT NULL,
    command_type TEXT NOT NULL,
    operation_key TEXT NOT NULL,
    payload TEXT NOT NULL,
    status TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    claimed_by TEXT NULL,
    claimed_until INTEGER NULL,
    result TEXT NOT NULL DEFAULT 'null',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(binding_id) REFERENCES orchestration_bindings(id) ON DELETE CASCADE,
    UNIQUE(binding_id, operation_key)
);
CREATE INDEX idx_orchestration_commands_claim
    ON orchestration_commands(status, claimed_until, created_at);
CREATE TABLE orchestration_evidence (
    id BLOB PRIMARY KEY,
    binding_id BLOB NOT NULL,
    epoch INTEGER NULL,
    kind TEXT NOT NULL,
    subject_revision TEXT NULL,
    payload TEXT NOT NULL,
    source_event_id BLOB NULL,
    created_at INTEGER NOT NULL,
    FOREIGN KEY(binding_id) REFERENCES orchestration_bindings(id) ON DELETE CASCADE,
    FOREIGN KEY(source_event_id) REFERENCES ingress_events(id) ON DELETE SET NULL
);
CREATE INDEX idx_orchestration_evidence_binding
    ON orchestration_evidence(binding_id, created_at);
CREATE TABLE orchestration_adapter_revisions (
    id BLOB PRIMARY KEY,
    adapter_id BLOB NOT NULL,
    revision INTEGER NOT NULL,
    kind_version TEXT NOT NULL,
    configuration TEXT NOT NULL,
    identity_configuration TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    actor_id BLOB NULL, transport TEXT NOT NULL DEFAULT 'webhook', authentication TEXT NOT NULL DEFAULT '{"kind":"secrets","secret_bindings":{}}', schema_digest TEXT,
    FOREIGN KEY(adapter_id) REFERENCES orchestration_adapters(id) ON DELETE CASCADE,
    UNIQUE(adapter_id, revision)
);
CREATE TABLE external_operations (
    id BLOB PRIMARY KEY,
    binding_id BLOB NOT NULL,
    operation_key TEXT NOT NULL,
    provider TEXT NOT NULL,
    action TEXT NOT NULL,
    semantics TEXT NOT NULL,
    attempt INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL,
    ambiguous INTEGER NOT NULL DEFAULT 0,
    provenance TEXT NOT NULL,
    receipt TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL, epoch INTEGER NOT NULL DEFAULT 0, workflow_run_id BLOB NULL, effect_id BLOB NULL,
    FOREIGN KEY(binding_id) REFERENCES orchestration_bindings(id) ON DELETE CASCADE,
    UNIQUE(binding_id, operation_key)
);
CREATE INDEX idx_external_operations_status
    ON external_operations(binding_id, status, updated_at);
CREATE INDEX idx_orchestration_bindings_adapter
    ON orchestration_bindings(adapter_id, adapter_revision);
CREATE UNIQUE INDEX idx_external_operations_effect
    ON external_operations(effect_id);
CREATE INDEX idx_workspace_abandonment_delivery
    ON workspace_leases(status, abandonment_notified_at, updated_at);
CREATE INDEX idx_orchestration_evidence_source_event
    ON orchestration_evidence(source_event_id);
CREATE TABLE orchestration_correlation_aliases (
    id BLOB PRIMARY KEY,
    binding_id BLOB NOT NULL,
    org_scope TEXT NOT NULL,
    source TEXT NOT NULL,
    scope TEXT NOT NULL,
    correlation_key TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(binding_id) REFERENCES orchestration_bindings(id) ON DELETE CASCADE,
    UNIQUE(org_scope, source, scope, correlation_key)
);
CREATE INDEX idx_orchestration_aliases_binding
    ON orchestration_correlation_aliases(binding_id, created_at);
CREATE TABLE orchestration_adapter_polls (
    adapter_id BLOB PRIMARY KEY,
    revision INTEGER NOT NULL,
    checkpoint TEXT NOT NULL DEFAULT 'null',
    next_poll_at INTEGER NOT NULL,
    claimed_by TEXT NULL,
    claimed_until INTEGER NULL,
    last_attempt_at INTEGER NULL,
    last_success_at INTEGER NULL,
    last_error TEXT NULL,
    FOREIGN KEY(adapter_id) REFERENCES orchestration_adapters(id) ON DELETE CASCADE
);
CREATE INDEX idx_orchestration_adapter_polls_due ON orchestration_adapter_polls(next_poll_at, claimed_until);
CREATE INDEX idx_pipeline_member_attempts_archive
    ON pipeline_member_attempts(created_at, pipeline_run_id, id);
CREATE INDEX idx_workflow_files_archive
    ON workflow_files(created_at, scope, workflow_run_id, id);
CREATE INDEX idx_ingress_admissions_archive
    ON ingress_admissions(status, created_at, id);
CREATE INDEX idx_ingress_events_archive
    ON ingress_events(received_at, admission_id, id);
CREATE INDEX idx_orchestration_bindings_archive
    ON orchestration_bindings(status, created_at, id);
CREATE INDEX idx_orchestration_epochs_archive
    ON orchestration_epochs(created_at, binding_id, id);
CREATE INDEX idx_orchestration_reductions_archive
    ON orchestration_event_reductions(created_at, binding_id, id);
CREATE INDEX idx_orchestration_intents_archive
    ON orchestration_pending_intents(created_at, binding_id, id);
CREATE INDEX idx_orchestration_commands_archive
    ON orchestration_commands(status, created_at, binding_id, id);
CREATE INDEX idx_orchestration_evidence_archive
    ON orchestration_evidence(created_at, binding_id, id);
CREATE INDEX idx_external_operations_archive
    ON external_operations(status, created_at, binding_id, id);
CREATE INDEX idx_workspace_leases_archive
    ON workspace_leases(status, created_at, admission_id, id);
CREATE INDEX idx_workflow_mutexes_archive
    ON workflow_mutexes(holder_run_id, updated_at, name);
CREATE INDEX idx_replicas_owner_kicked
    ON replicas(registered_by_principal_id, kicked_at);
CREATE TABLE calendar_subscriptions (
    id BLOB PRIMARY KEY,
    principal_id BLOB NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    scope_kind TEXT NOT NULL,
    scope_id BLOB NULL,
    token_hash TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL
);
CREATE INDEX idx_calendar_subscriptions_principal ON calendar_subscriptions(principal_id);
CREATE TABLE ingress_control_gates (
    target_kind TEXT NOT NULL,
    target_id BLOB NOT NULL,
    owner_scope_kind TEXT NOT NULL,
    owner_scope_id BLOB NULL,
    mode TEXT NOT NULL,
    updated_by BLOB NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY(target_kind, target_id)
);
CREATE TABLE ingress_control_events (
    id BLOB PRIMARY KEY,
    target_kind TEXT NOT NULL,
    target_id BLOB NOT NULL,
    owner_scope_kind TEXT NOT NULL,
    owner_scope_id BLOB NULL,
    gate_mode TEXT NOT NULL,
    source TEXT NOT NULL,
    event_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    correlation_key TEXT NOT NULL,
    payload TEXT NOT NULL,
    provenance TEXT NOT NULL DEFAULT '{}',
    occurred_at INTEGER NULL,
    state TEXT NOT NULL,
    reviewed_by BLOB NULL,
    last_error TEXT NULL,
    received_at INTEGER NOT NULL,
    resolved_at INTEGER NULL, adapter TEXT NULL, caller_org_id BLOB NULL, claim_token BLOB NULL, claimed_until INTEGER NULL,
    UNIQUE(target_kind, target_id, source, event_id)
);
CREATE INDEX idx_ingress_control_events_queue
    ON ingress_control_events(target_kind, target_id, state, received_at, id);
CREATE INDEX idx_ingress_control_events_scope
    ON ingress_control_events(owner_scope_kind, owner_scope_id, received_at);
CREATE TABLE broker_ingress_sessions (
    scope_key TEXT PRIMARY KEY,
    scope_kind TEXT NOT NULL,
    scope_id BLOB NULL,
    mode TEXT NOT NULL,
    updated_by BLOB NULL,
    updated_at INTEGER NOT NULL
, expires_at INTEGER NOT NULL DEFAULT 0);
CREATE TABLE broker_ingress_messages (
    id BLOB PRIMARY KEY,
    scope_key TEXT NOT NULL,
    scope_kind TEXT NOT NULL,
    scope_id BLOB NULL,
    delivery_id BLOB NOT NULL,
    dedupe_key TEXT NOT NULL,
    command_kind TEXT NOT NULL,
    command TEXT NOT NULL,
    state TEXT NOT NULL,
    reviewed_by BLOB NULL,
    last_error TEXT NULL,
    received_at INTEGER NOT NULL,
    resolved_at INTEGER NULL,
    UNIQUE(scope_key, dedupe_key)
);
CREATE INDEX idx_broker_ingress_messages_queue
    ON broker_ingress_messages(scope_key, state, received_at, id);
CREATE INDEX idx_broker_ingress_messages_resolved
    ON broker_ingress_messages(resolved_at, id);
CREATE TABLE broker_messages (
    id BLOB PRIMARY KEY,
    channel TEXT NOT NULL,
    direction TEXT NOT NULL,
    message_kind TEXT NOT NULL,
    workflow_run_id BLOB NULL,
    delivery_id BLOB NULL,
    dedupe_key TEXT NULL,
    trace_id BLOB NULL,
    payload TEXT NOT NULL,
    occurred_at INTEGER NOT NULL
, adapter_id BLOB NULL, poll_attempt_id BLOB NULL);
CREATE INDEX idx_broker_messages_workflow
    ON broker_messages(workflow_run_id, occurred_at, id);
CREATE INDEX idx_broker_messages_channel
    ON broker_messages(channel, occurred_at, id);
CREATE INDEX idx_broker_messages_retention
    ON broker_messages(occurred_at, id);
CREATE TABLE execution_profiles (
    id BLOB PRIMARY KEY NOT NULL,
    org_id BLOB NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL,
    credential_scopes TEXT NOT NULL,
    collection_json TEXT NOT NULL,
    exposure_json TEXT NOT NULL,
    config_version INTEGER NOT NULL,
    config_digest TEXT NOT NULL,
    enabled BOOLEAN NOT NULL,
    current_revision INTEGER NULL,
    current_digest TEXT NULL,
    current_publisher_id BLOB NULL,
    published_at INTEGER NULL,
    expires_at INTEGER NULL,
    refresh_requested_at INTEGER NULL,
    health TEXT NOT NULL,
    last_error TEXT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX idx_execution_profiles_org_name
    ON execution_profiles(org_id, name);
CREATE TABLE execution_profile_revisions (
    profile_id BLOB NOT NULL REFERENCES execution_profiles(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    digest TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    publisher_id BLOB NULL,
    expires_at INTEGER NULL,
    created_at INTEGER NOT NULL,
    uri TEXT NOT NULL,
    PRIMARY KEY (profile_id, revision)
);
CREATE TABLE IF NOT EXISTS "settings" (
    id BLOB NOT NULL,
    org_id BLOB NULL,
    kind TEXT NOT NULL,
    scope TEXT NOT NULL,
    name TEXT NOT NULL,
    value BLOB NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX idx_settings_id ON settings(id);
CREATE UNIQUE INDEX idx_settings_org_alias
    ON settings(org_id, kind, scope, name) WHERE org_id IS NOT NULL;
CREATE UNIQUE INDEX idx_settings_platform_alias
    ON settings(kind, scope, name) WHERE org_id IS NULL;
CREATE UNIQUE INDEX idx_execution_profiles_platform_name
    ON execution_profiles(name) WHERE org_id IS NULL;
CREATE UNIQUE INDEX idx_notifications_dedupe_key ON notifications(dedupe_key);
CREATE INDEX idx_notifications_org_created ON notifications(org_id, created_at DESC);
CREATE INDEX idx_notification_policies_org ON notification_policies(org_id, workflow_id);
CREATE TABLE notification_receipts (
    notification_id BLOB NOT NULL REFERENCES notifications(id) ON DELETE CASCADE,
    user_id BLOB NOT NULL,
    read_at INTEGER NULL,
    dismissed_at INTEGER NULL,
    PRIMARY KEY (notification_id, user_id)
);
CREATE INDEX idx_notification_receipts_user
    ON notification_receipts(user_id, dismissed_at, read_at);
CREATE TABLE teams (
    id BLOB PRIMARY KEY,
    name TEXT NOT NULL,
    scope_kind TEXT NOT NULL,
    scope_id BLOB NULL,
    created_at INTEGER NOT NULL,
    CHECK (scope_kind IN ('platform', 'organization')),
    CHECK ((scope_kind = 'platform' AND scope_id IS NULL) OR (scope_kind = 'organization' AND scope_id IS NOT NULL))
);
CREATE UNIQUE INDEX idx_teams_platform_name ON teams(name) WHERE scope_kind = 'platform';
CREATE UNIQUE INDEX idx_teams_organization_name ON teams(scope_id, name) WHERE scope_kind = 'organization';
CREATE TABLE execution_profile_agent_statuses (
    profile_id BLOB NOT NULL REFERENCES execution_profiles(id) ON DELETE CASCADE,
    agent_id BLOB NOT NULL,
    config_digest TEXT NOT NULL,
    approval TEXT NOT NULL,
    last_seen_at INTEGER NOT NULL,
    last_attempt_at INTEGER NULL,
    last_success_at INTEGER NULL,
    last_error TEXT NULL,
    PRIMARY KEY (profile_id, agent_id, config_digest)
);
CREATE INDEX idx_execution_profile_agent_statuses_current
    ON execution_profile_agent_statuses(profile_id, config_digest, last_seen_at DESC);
CREATE TABLE execution_profile_operations (
    id BLOB PRIMARY KEY NOT NULL,
    profile_id BLOB NOT NULL REFERENCES execution_profiles(id) ON DELETE CASCADE,
    config_digest TEXT NOT NULL,
    kind TEXT NOT NULL,
    state TEXT NOT NULL,
    active_key INTEGER NULL,
    requested_at INTEGER NOT NULL,
    requested_by BLOB NULL,
    claimed_by BLOB NULL,
    started_at INTEGER NULL,
    lease_expires_at INTEGER NULL,
    completed_at INTEGER NULL,
    error TEXT NULL
);
CREATE INDEX idx_execution_profile_operations_latest
    ON execution_profile_operations(profile_id, config_digest, requested_at DESC);
CREATE INDEX idx_execution_profile_operations_pending
    ON execution_profile_operations(state, requested_at ASC);
CREATE UNIQUE INDEX idx_execution_profile_operations_one_active
    ON execution_profile_operations(profile_id, config_digest, active_key);
CREATE TRIGGER human_platform_role_insert BEFORE INSERT ON role_assignments
WHEN NEW.principal_kind = 'user' AND NEW.scope_key = 'platform' AND NEW.role <> 'admin'
BEGIN SELECT RAISE(ABORT, 'human platform access must be admin or absent'); END;
CREATE TRIGGER human_platform_role_update BEFORE UPDATE ON role_assignments
WHEN NEW.principal_kind = 'user' AND NEW.scope_key = 'platform' AND NEW.role <> 'admin'
BEGIN SELECT RAISE(ABORT, 'human platform access must be admin or absent'); END;
CREATE TABLE durable_workspaces (
    id BLOB PRIMARY KEY,
    org_id BLOB NULL,
    updated_at INTEGER NOT NULL,
    tenant_key TEXT NOT NULL,
    workspace_key TEXT NOT NULL,
    head_version INTEGER NOT NULL DEFAULT 0,
    revision INTEGER NOT NULL DEFAULT 1,
    deleted_at INTEGER NULL,
    metadata_json TEXT NOT NULL,
    UNIQUE (tenant_key, workspace_key)
);
CREATE TABLE workspace_checkouts (
    id BLOB PRIMARY KEY,
    workspace_id BLOB NOT NULL REFERENCES durable_workspaces(id),
    effect_id BLOB NOT NULL,
    attempt INTEGER NOT NULL,
    base_version INTEGER NOT NULL,
    writer INTEGER NOT NULL,
    fence INTEGER NOT NULL,
    leased_until INTEGER NOT NULL,
    checkout_json TEXT NOT NULL,
    UNIQUE (workspace_id, effect_id, attempt)
);
CREATE INDEX idx_workspace_checkouts_lease ON workspace_checkouts(workspace_id, leased_until);
CREATE TABLE resource_ownership (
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
    CHECK (resource_type IN ('workflow', 'pipeline', 'function_package', 'console_session', 'setting', 'execution_profile', 'orchestration_adapter', 'library_file', 'notification_policy', 'workspace')),
    CHECK (tenant_scope_kind IN ('platform', 'organization')),
    CHECK (owner_scope_kind IN ('platform', 'organization', 'team', 'user')),
    CHECK ((tenant_scope_kind = 'platform' AND tenant_scope_id IS NULL) OR (tenant_scope_kind = 'organization' AND tenant_scope_id IS NOT NULL)),
    CHECK ((owner_scope_kind = 'platform' AND owner_scope_id IS NULL) OR (owner_scope_kind <> 'platform' AND owner_scope_id IS NOT NULL)),
    CHECK (tenant_scope_kind <> 'platform' OR owner_scope_kind = 'platform')
);
CREATE INDEX idx_resource_ownership_owner ON resource_ownership(owner_scope_kind, owner_scope_id);
CREATE INDEX idx_resource_ownership_tenant ON resource_ownership(tenant_scope_kind, tenant_scope_id);
CREATE TABLE workspace_pins (
    workspace_id BLOB NOT NULL,
    version INTEGER NOT NULL,
    workflow_run_id BLOB NOT NULL,
    PRIMARY KEY (workspace_id, version, workflow_run_id)
);
CREATE TABLE orchestration_adapter_poll_dispatches (
    id BLOB PRIMARY KEY,
    adapter_id BLOB NOT NULL,
    adapter_revision INTEGER NOT NULL,
    profile_id BLOB NOT NULL,
    claim_owner TEXT NOT NULL,
    command TEXT NOT NULL,
    state TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL, dry_run INTEGER NOT NULL DEFAULT FALSE, deadline_at INTEGER NOT NULL DEFAULT 0, result TEXT NULL, last_error TEXT NULL, publication_token BLOB NULL, publication_until INTEGER NULL,
    FOREIGN KEY(adapter_id) REFERENCES orchestration_adapters(id) ON DELETE CASCADE
);
CREATE INDEX idx_adapter_poll_dispatches_adapter ON orchestration_adapter_poll_dispatches(adapter_id, state);
CREATE TABLE adapter_deliveries (
 id BLOB PRIMARY KEY, adapter_id BLOB NOT NULL, delivery_key VARCHAR(544) NOT NULL,
 data TEXT NOT NULL, state VARCHAR(32) NOT NULL,
 received_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
 claim_token BLOB NULL, claimed_until INTEGER NULL,
 UNIQUE(adapter_id, delivery_key)
);
CREATE INDEX idx_adapter_deliveries_state ON adapter_deliveries(state, received_at);
CREATE TABLE adapter_inspection (
 adapter_id BLOB PRIMARY KEY, mode VARCHAR(32) NOT NULL
);
CREATE TABLE orchestration_debug_controls (
 pipeline_id BLOB PRIMARY KEY, paused INTEGER NOT NULL, steps INTEGER NOT NULL
);
CREATE INDEX idx_broker_messages_adapter ON broker_messages(adapter_id, occurred_at);
CREATE TABLE workspace_objects (
    workspace_id BLOB NOT NULL REFERENCES durable_workspaces(id),
    object_id VARCHAR(64) NOT NULL,
    pack_id VARCHAR(128) NOT NULL,
    location_json TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (workspace_id, object_id)
);
CREATE INDEX idx_workspace_objects_pack ON workspace_objects(workspace_id, pack_id);
CREATE TABLE workspace_receipts (
    id BLOB PRIMARY KEY,
    workspace_id BLOB NOT NULL REFERENCES durable_workspaces(id),
    checkout_id BLOB NOT NULL,
    fence INTEGER NOT NULL,
    receipt_json TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    consumed INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX idx_workspace_receipts_checkout ON workspace_receipts(checkout_id, consumed);
CREATE TABLE workspace_downloads (
    id BLOB PRIMARY KEY,
    workspace_id BLOB NOT NULL REFERENCES durable_workspaces(id),
    version INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    download_json TEXT NOT NULL
);
CREATE INDEX idx_workspace_downloads_expiry ON workspace_downloads(workspace_id, version, expires_at);
CREATE TABLE workspace_gc_state (
    workspace_id BLOB PRIMARY KEY REFERENCES durable_workspaces(id),
    token BLOB NOT NULL,
    fence INTEGER NOT NULL DEFAULT 0,
    lease_until INTEGER NOT NULL DEFAULT 0,
    last_revision INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE workspace_gc_objects (
    workspace_id BLOB NOT NULL,
    fence INTEGER NOT NULL,
    object_id VARCHAR(64) NOT NULL,
    pack_id VARCHAR(128) NOT NULL,
    location_json TEXT NOT NULL,
    PRIMARY KEY (workspace_id, fence, object_id)
);
CREATE TABLE workspace_retired_packs (
    workspace_id BLOB NOT NULL,
    pack_id VARCHAR(128) NOT NULL,
    delete_after INTEGER NOT NULL,
    PRIMARY KEY (workspace_id, pack_id)
);
CREATE TABLE workspace_readers (
    id BLOB PRIMARY KEY,
    workspace_id BLOB NOT NULL REFERENCES durable_workspaces(id),
    version INTEGER NOT NULL,
    lease_until INTEGER NOT NULL
);
CREATE INDEX idx_workspace_readers_lease ON workspace_readers(workspace_id, lease_until);
CREATE TABLE workspace_snapshots (
    workflow_run_id BLOB NULL,
    workspace_id BLOB NOT NULL REFERENCES durable_workspaces(id),
    version INTEGER NOT NULL,
    effect_id BLOB NULL,
    attempt INTEGER NULL,
    revision_id TEXT NOT NULL,
    snapshot_json TEXT NOT NULL,
    deleted_at INTEGER NULL,
    PRIMARY KEY (workspace_id, version),
    UNIQUE (workspace_id, effect_id, attempt)
);
CREATE INDEX idx_workspace_snapshot_uri ON workspace_snapshots(revision_id);
CREATE INDEX idx_workspace_snapshot_run ON workspace_snapshots(workspace_id, workflow_run_id, version);
CREATE TABLE workspace_transfers (
    id BLOB PRIMARY KEY,
    workspace_id BLOB NOT NULL REFERENCES durable_workspaces(id),
    version INTEGER NOT NULL,
    importing INTEGER NOT NULL,
    state VARCHAR(20) NOT NULL,
    token BLOB NOT NULL,
    lease_until INTEGER NOT NULL DEFAULT 0,
    progress INTEGER NOT NULL DEFAULT 0,
    archive_uri TEXT NULL,
    error TEXT NULL,
    expires_at INTEGER NOT NULL,
    job_json TEXT NOT NULL
);
CREATE INDEX idx_workspace_transfers_pending ON workspace_transfers(state, lease_until);
CREATE INDEX idx_workspace_transfers_roots ON workspace_transfers(workspace_id, version, expires_at);
CREATE INDEX idx_workspace_receipts_workspace ON workspace_receipts(workspace_id);
CREATE INDEX idx_adapter_deliveries_adapter_received
    ON adapter_deliveries(adapter_id, received_at, id);
CREATE INDEX idx_adapter_deliveries_adapter_state_received
    ON adapter_deliveries(adapter_id, state, received_at, id);
CREATE INDEX idx_adapter_poll_dispatches_adapter_created
    ON orchestration_adapter_poll_dispatches(adapter_id, created_at, id);
CREATE INDEX idx_notification_deliveries_workflow_run
    ON notification_deliveries(workflow_run_id);
CREATE TABLE notification_interactions (
    id BLOB PRIMARY KEY NOT NULL,
    notification_id BLOB NOT NULL UNIQUE,
    org_id BLOB NULL,
    target_json TEXT NOT NULL,
    actions_json TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'open',
    resolved_action TEXT NULL,
    resolved_by BLOB NULL,
    resolved_at INTEGER NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(notification_id) REFERENCES notifications(id) ON DELETE CASCADE,
    FOREIGN KEY(resolved_by) REFERENCES users(id) ON DELETE SET NULL
);
CREATE TABLE notification_conversations (
    id BLOB PRIMARY KEY NOT NULL,
    interaction_id BLOB NOT NULL,
    delivery_id BLOB NOT NULL,
    org_scope TEXT NOT NULL,
    source TEXT NOT NULL,
    scope TEXT NOT NULL,
    correlation_key TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE(org_scope, source, scope, correlation_key),
    FOREIGN KEY(interaction_id) REFERENCES notification_interactions(id) ON DELETE CASCADE,
    FOREIGN KEY(delivery_id) REFERENCES notification_deliveries(id) ON DELETE CASCADE
);
CREATE INDEX idx_notification_conversations_interaction
    ON notification_conversations(interaction_id, created_at);
CREATE INDEX idx_notification_conversations_delivery
    ON notification_conversations(delivery_id);
CREATE INDEX idx_notification_interactions_resolved_by
    ON notification_interactions(resolved_by);
CREATE TABLE workflow_ai_usage (
    event_id BLOB PRIMARY KEY,
    effect_id BLOB NOT NULL REFERENCES workflow_effects(id) ON DELETE CASCADE,
    workflow_run_id BLOB NOT NULL REFERENCES workflow_runs(id) ON DELETE CASCADE,
    workflow_id BLOB NOT NULL REFERENCES workflows(id) ON DELETE CASCADE,
    node_id TEXT NULL,
    attempt INTEGER NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    input_tokens INTEGER NOT NULL,
    cached_input_tokens INTEGER NOT NULL,
    cache_creation_input_tokens INTEGER NOT NULL,
    output_tokens INTEGER NOT NULL,
    reasoning_tokens INTEGER NOT NULL,
    cost_microusd INTEGER NULL,
    cost_source TEXT NULL,
    recorded_at INTEGER NOT NULL
);
CREATE INDEX idx_workflow_ai_usage_run ON workflow_ai_usage(workflow_run_id, recorded_at);
CREATE INDEX idx_workflow_ai_usage_workflow ON workflow_ai_usage(workflow_id, recorded_at);
CREATE INDEX idx_workflow_ai_usage_effect ON workflow_ai_usage(effect_id);
CREATE TABLE IF NOT EXISTS "orchestration_adapters" (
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
CREATE UNIQUE INDEX idx_orchestration_adapter_org_name
    ON orchestration_adapters(org_id, name) WHERE org_id IS NOT NULL;
CREATE UNIQUE INDEX idx_orchestration_adapter_platform_name
    ON orchestration_adapters(name) WHERE org_id IS NULL;
