--
-- PostgreSQL database dump
--


-- Dumped from database version 16.15 (Debian 16.15-1.pgdg13+2)
-- Dumped by pg_dump version 16.15 (Debian 16.15-1.pgdg13+2)

SET statement_timeout = 0;
SET lock_timeout = 0;
SET idle_in_transaction_session_timeout = 0;
SET client_encoding = 'UTF8';
SET standard_conforming_strings = on;
SET check_function_bodies = false;
SET xmloption = content;
SET client_min_messages = warning;
SET row_security = off;

SET default_tablespace = '';

SET default_table_access_method = heap;

--
-- Name: adapter_deliveries; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.adapter_deliveries (
    id uuid NOT NULL,
    adapter_id uuid NOT NULL,
    delivery_key character varying(544) NOT NULL,
    data text NOT NULL,
    state character varying(32) NOT NULL,
    received_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    claim_token uuid,
    claimed_until bigint
);


--
-- Name: adapter_inspection; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.adapter_inspection (
    adapter_id uuid NOT NULL,
    mode character varying(32) NOT NULL
);


--
-- Name: agent_directives; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.agent_directives (
    directive_id uuid NOT NULL,
    replica_id uuid NOT NULL,
    kind_json text NOT NULL,
    state text DEFAULT 'pending'::text NOT NULL,
    issued_at bigint NOT NULL,
    expires_at bigint NOT NULL,
    published_at bigint,
    completed_at bigint,
    payload_json text DEFAULT 'null'::text NOT NULL,
    message text,
    attempts bigint DEFAULT 0 NOT NULL,
    claimed_at bigint,
    claimed_by_runtime_id text
);


--
-- Name: agent_enrollment_tokens; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.agent_enrollment_tokens (
    token_id text NOT NULL,
    sealed_secret bytea NOT NULL,
    org_id uuid,
    labels_json text NOT NULL,
    service_url text NOT NULL,
    spki_pin text,
    expires_at bigint NOT NULL,
    consumed_at bigint,
    issued_by uuid,
    created_at bigint NOT NULL,
    permanent boolean DEFAULT false NOT NULL
);


--
-- Name: api_keys; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.api_keys (
    id uuid NOT NULL,
    name text NOT NULL,
    principal_kind text NOT NULL,
    principal_id uuid NOT NULL,
    system_role text,
    org_id uuid,
    action_ceiling_json text,
    key_prefix text NOT NULL,
    key_hash text NOT NULL,
    last_used_at bigint,
    expires_at bigint,
    disabled boolean NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: archive_marks; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.archive_marks (
    id uuid NOT NULL,
    table_name text NOT NULL,
    primary_key text NOT NULL,
    created_at bigint NOT NULL,
    eligible_before bigint NOT NULL,
    archive_day text NOT NULL,
    status text DEFAULT 'marked'::text NOT NULL,
    claimed_by text,
    claimed_until bigint,
    attempts bigint DEFAULT 0 NOT NULL,
    last_error text,
    marked_at bigint NOT NULL,
    archived_at bigint
);


--
-- Name: audit_log; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.audit_log (
    id uuid NOT NULL,
    actor_id uuid,
    actor_kind text DEFAULT 'unknown'::text NOT NULL,
    action text NOT NULL,
    resource_type text,
    resource_id uuid,
    outcome text DEFAULT 'success'::text NOT NULL,
    detail text,
    metadata text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: auth_sessions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.auth_sessions (
    id uuid NOT NULL,
    user_id uuid NOT NULL,
    refresh_token_hash text NOT NULL,
    expires_at bigint NOT NULL,
    revoked boolean NOT NULL,
    created_at bigint NOT NULL,
    refresh_count bigint DEFAULT 0 NOT NULL,
    last_seen_at bigint DEFAULT 0 NOT NULL,
    user_agent text,
    ip_address text
);


--
-- Name: automation_records; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.automation_records (
    id uuid NOT NULL,
    record_type text NOT NULL,
    workflow_run_id uuid,
    external_item_id uuid,
    node_id text,
    provider text DEFAULT ''::text NOT NULL,
    resource_type text DEFAULT ''::text NOT NULL,
    external_id text DEFAULT ''::text NOT NULL,
    status text DEFAULT ''::text NOT NULL,
    title text,
    url text,
    body text,
    path text,
    prompt text,
    approval_type text,
    resolved_by text,
    resolved_at bigint,
    metadata text DEFAULT '{}'::text NOT NULL,
    data text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: broker_ingress_messages; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.broker_ingress_messages (
    id uuid NOT NULL,
    scope_key text NOT NULL,
    scope_kind text NOT NULL,
    scope_id uuid,
    delivery_id uuid NOT NULL,
    dedupe_key text NOT NULL,
    command_kind text NOT NULL,
    command text NOT NULL,
    state text NOT NULL,
    reviewed_by uuid,
    last_error text,
    received_at bigint NOT NULL,
    resolved_at bigint
);


--
-- Name: broker_ingress_sessions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.broker_ingress_sessions (
    scope_key text NOT NULL,
    scope_kind text NOT NULL,
    scope_id uuid,
    mode text NOT NULL,
    updated_by uuid,
    updated_at bigint NOT NULL,
    expires_at bigint DEFAULT 0 NOT NULL
);


--
-- Name: broker_messages; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.broker_messages (
    id uuid NOT NULL,
    channel text NOT NULL,
    direction text NOT NULL,
    message_kind text NOT NULL,
    workflow_run_id uuid,
    delivery_id uuid,
    dedupe_key text,
    trace_id uuid,
    payload text NOT NULL,
    occurred_at bigint NOT NULL,
    adapter_id uuid,
    poll_attempt_id uuid
);


--
-- Name: calendar_subscriptions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.calendar_subscriptions (
    id uuid NOT NULL,
    principal_id uuid NOT NULL,
    scope_kind text NOT NULL,
    scope_id uuid,
    token_hash text NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: catalog_items; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.catalog_items (
    id uuid NOT NULL,
    uri text NOT NULL,
    item_type text NOT NULL,
    name text NOT NULL,
    version text NOT NULL,
    document text DEFAULT '{}'::text NOT NULL,
    metadata text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: console_bindings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.console_bindings (
    id uuid NOT NULL,
    session_id uuid NOT NULL,
    name text NOT NULL,
    cell_id uuid,
    value text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: console_cells; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.console_cells (
    id uuid NOT NULL,
    session_id uuid NOT NULL,
    "position" bigint NOT NULL,
    label text,
    source text NOT NULL,
    kind text,
    status text NOT NULL,
    result text,
    error text,
    workflow_run_id uuid,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: console_functions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.console_functions (
    id uuid NOT NULL,
    session_id uuid NOT NULL,
    cell_id uuid NOT NULL,
    name text NOT NULL,
    is_task boolean NOT NULL,
    source text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: console_sessions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.console_sessions (
    id uuid NOT NULL,
    org_id uuid,
    name text NOT NULL,
    created_by uuid,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: dead_letters; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.dead_letters (
    id uuid NOT NULL,
    channel text NOT NULL,
    event_id uuid,
    dedupe_key text,
    attempts bigint DEFAULT 0 NOT NULL,
    error text DEFAULT ''::text NOT NULL,
    payload text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: durable_workspaces; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.durable_workspaces (
    id uuid NOT NULL,
    org_id uuid,
    updated_at bigint NOT NULL,
    tenant_key text NOT NULL,
    workspace_key text NOT NULL,
    head_version bigint DEFAULT 0 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    deleted_at bigint,
    metadata_json text NOT NULL
);


--
-- Name: execution_profile_agent_statuses; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.execution_profile_agent_statuses (
    profile_id uuid NOT NULL,
    agent_id uuid NOT NULL,
    config_digest text NOT NULL,
    approval text NOT NULL,
    last_seen_at bigint NOT NULL,
    last_attempt_at bigint,
    last_success_at bigint,
    last_error text
);


--
-- Name: execution_profile_operations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.execution_profile_operations (
    id uuid NOT NULL,
    profile_id uuid NOT NULL,
    config_digest text NOT NULL,
    kind text NOT NULL,
    state text NOT NULL,
    active_key bigint,
    requested_at bigint NOT NULL,
    requested_by uuid,
    claimed_by uuid,
    started_at bigint,
    lease_expires_at bigint,
    completed_at bigint,
    error text
);


--
-- Name: execution_profile_revisions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.execution_profile_revisions (
    profile_id uuid NOT NULL,
    revision bigint NOT NULL,
    digest text NOT NULL,
    size_bytes bigint NOT NULL,
    publisher_id uuid,
    expires_at bigint,
    created_at bigint NOT NULL,
    uri text NOT NULL
);


--
-- Name: execution_profiles; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.execution_profiles (
    id uuid NOT NULL,
    org_id uuid,
    name text NOT NULL,
    description text NOT NULL,
    credential_scopes text NOT NULL,
    collection_json text NOT NULL,
    exposure_json text NOT NULL,
    config_version bigint NOT NULL,
    config_digest text NOT NULL,
    enabled boolean NOT NULL,
    current_revision bigint,
    current_digest text,
    current_publisher_id uuid,
    published_at bigint,
    expires_at bigint,
    refresh_requested_at bigint,
    health text NOT NULL,
    last_error text,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: external_operations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.external_operations (
    id uuid NOT NULL,
    binding_id uuid NOT NULL,
    operation_key text NOT NULL,
    provider text NOT NULL,
    action text NOT NULL,
    semantics text NOT NULL,
    attempt bigint DEFAULT 0 NOT NULL,
    status text NOT NULL,
    ambiguous boolean DEFAULT false NOT NULL,
    provenance text NOT NULL,
    receipt text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    epoch bigint DEFAULT 0 NOT NULL,
    workflow_run_id uuid,
    effect_id uuid
);


--
-- Name: freeze_windows; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.freeze_windows (
    id uuid NOT NULL,
    org_id uuid,
    workflow_id uuid,
    name text NOT NULL,
    reason text,
    starts_at bigint NOT NULL,
    ends_at bigint NOT NULL,
    enabled boolean DEFAULT true NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    schedule text
);


--
-- Name: function_adapter_workflows; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.function_adapter_workflows (
    id uuid NOT NULL,
    export_id uuid NOT NULL,
    workflow_id uuid NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: function_aliases; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.function_aliases (
    id uuid NOT NULL,
    package_id uuid NOT NULL,
    name text NOT NULL,
    version_id uuid NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: function_artifacts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.function_artifacts (
    digest text NOT NULL,
    size_bytes bigint NOT NULL,
    uri text NOT NULL,
    media_type text DEFAULT 'application/zip'::text NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: function_exports; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.function_exports (
    id uuid NOT NULL,
    version_id uuid NOT NULL,
    name text NOT NULL,
    handler text NOT NULL,
    description text,
    input text DEFAULT '[]'::text NOT NULL,
    output text DEFAULT '[]'::text NOT NULL,
    limits text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: function_packages; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.function_packages (
    id uuid NOT NULL,
    org_id uuid,
    namespace text,
    name text NOT NULL,
    identity_key text NOT NULL,
    description text,
    latest_version bigint,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    archived_at bigint
);


--
-- Name: function_versions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.function_versions (
    id uuid NOT NULL,
    package_id uuid NOT NULL,
    version bigint NOT NULL,
    artifact_digest text NOT NULL,
    manifest text DEFAULT '{}'::text NOT NULL,
    runtime text DEFAULT '{}'::text NOT NULL,
    published_by uuid,
    created_at bigint NOT NULL
);


--
-- Name: gates; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.gates (
    id uuid NOT NULL,
    workflow_run_id uuid NOT NULL,
    node_id text DEFAULT ''::text NOT NULL,
    kind text DEFAULT 'manual'::text NOT NULL,
    status text DEFAULT 'pending'::text NOT NULL,
    label text,
    reason text,
    resolved_by text,
    resolved_at bigint,
    metadata text DEFAULT '{}'::text NOT NULL,
    data text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: idempotency_keys; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.idempotency_keys (
    id uuid NOT NULL,
    scope text NOT NULL,
    key text NOT NULL,
    result text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL,
    owner_node_run_id uuid,
    claimed_at bigint,
    completed_at bigint
);


--
-- Name: ingress_admissions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.ingress_admissions (
    id uuid NOT NULL,
    org_scope text NOT NULL,
    scope text NOT NULL,
    correlation_key text NOT NULL,
    generation bigint NOT NULL,
    workflow_id uuid,
    pipeline_id uuid,
    status text NOT NULL,
    workflow_run_id uuid,
    pipeline_run_id uuid,
    policy text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    CONSTRAINT ingress_admissions_check CHECK (((workflow_id IS NOT NULL) <> (pipeline_id IS NOT NULL)))
);


--
-- Name: ingress_control_events; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.ingress_control_events (
    id uuid NOT NULL,
    target_kind text NOT NULL,
    target_id uuid NOT NULL,
    owner_scope_kind text NOT NULL,
    owner_scope_id uuid,
    gate_mode text NOT NULL,
    source text NOT NULL,
    event_id text NOT NULL,
    event_type text NOT NULL,
    correlation_key text NOT NULL,
    payload text NOT NULL,
    provenance text DEFAULT '{}'::text NOT NULL,
    occurred_at bigint,
    state text NOT NULL,
    reviewed_by uuid,
    last_error text,
    received_at bigint NOT NULL,
    resolved_at bigint,
    adapter text,
    caller_org_id uuid,
    claim_token uuid,
    claimed_until bigint
);


--
-- Name: ingress_control_gates; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.ingress_control_gates (
    target_kind text NOT NULL,
    target_id uuid NOT NULL,
    owner_scope_kind text NOT NULL,
    owner_scope_id uuid,
    mode text NOT NULL,
    updated_by uuid,
    updated_at bigint NOT NULL
);


--
-- Name: ingress_events; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.ingress_events (
    id uuid NOT NULL,
    admission_id uuid NOT NULL,
    sequence bigint NOT NULL,
    generation bigint NOT NULL,
    source text NOT NULL,
    event_id text NOT NULL,
    event_type text NOT NULL,
    correlation_key text NOT NULL,
    payload text NOT NULL,
    occurred_at bigint,
    received_at bigint NOT NULL,
    disposition text NOT NULL,
    queue_state text NOT NULL,
    claim_token uuid,
    promoted_generation bigint,
    workflow_run_id uuid,
    pipeline_run_id uuid,
    provenance text DEFAULT '{}'::text NOT NULL
);


--
-- Name: notification_conversations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.notification_conversations (
    id uuid NOT NULL,
    interaction_id uuid NOT NULL,
    delivery_id uuid NOT NULL,
    org_scope character varying(255) NOT NULL,
    source character varying(255) NOT NULL,
    scope character varying(255) NOT NULL,
    correlation_key character varying(255) NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: notification_deliveries; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.notification_deliveries (
    id uuid NOT NULL,
    notification_id uuid NOT NULL,
    policy_id uuid,
    channel text NOT NULL,
    target text,
    status text DEFAULT 'pending'::text NOT NULL,
    attempts bigint DEFAULT 0 NOT NULL,
    last_error text,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    dedupe_key text,
    command_json text,
    published_at bigint,
    claimed_by text,
    claimed_until bigint,
    workflow_run_id uuid,
    response_json text,
    provider character varying(255),
    provider_function character varying(255)
);


--
-- Name: notification_interactions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.notification_interactions (
    id uuid NOT NULL,
    notification_id uuid NOT NULL,
    org_id uuid,
    target_json text NOT NULL,
    actions_json text NOT NULL,
    state character varying(32) DEFAULT 'open'::character varying NOT NULL,
    resolved_action character varying(255),
    resolved_by uuid,
    resolved_at bigint,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: notification_policies; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.notification_policies (
    id uuid NOT NULL,
    workflow_id uuid,
    name text NOT NULL,
    event text NOT NULL,
    severity text DEFAULT 'warning'::text NOT NULL,
    channel text DEFAULT 'in_app'::text NOT NULL,
    target text,
    threshold_seconds bigint,
    enabled boolean DEFAULT true NOT NULL,
    managed_by text,
    configuration text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    org_id uuid,
    provider character varying(255),
    provider_function character varying(255),
    interactive boolean DEFAULT false NOT NULL
);


--
-- Name: notification_receipts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.notification_receipts (
    notification_id uuid NOT NULL,
    user_id uuid NOT NULL,
    read_at bigint,
    dismissed_at bigint
);


--
-- Name: notifications; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.notifications (
    id uuid NOT NULL,
    workflow_run_id uuid,
    workflow_node_id text,
    channel text NOT NULL,
    severity text DEFAULT 'info'::text NOT NULL,
    title text NOT NULL,
    body text,
    target text,
    metadata text DEFAULT '{}'::text NOT NULL,
    read_at bigint,
    created_at bigint NOT NULL,
    dedupe_key text,
    org_id uuid,
    source_resource_type text,
    source_resource_id uuid
);


--
-- Name: orchestration_adapter_poll_dispatches; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_adapter_poll_dispatches (
    id uuid NOT NULL,
    adapter_id uuid NOT NULL,
    adapter_revision bigint NOT NULL,
    profile_id uuid NOT NULL,
    claim_owner text NOT NULL,
    command text NOT NULL,
    state text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    dry_run boolean DEFAULT false NOT NULL,
    deadline_at bigint DEFAULT 0 NOT NULL,
    result text,
    last_error text,
    publication_token uuid,
    publication_until bigint
);


--
-- Name: orchestration_adapter_polls; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_adapter_polls (
    adapter_id uuid NOT NULL,
    revision bigint NOT NULL,
    checkpoint text DEFAULT 'null'::text NOT NULL,
    next_poll_at bigint NOT NULL,
    claimed_by text,
    claimed_until bigint,
    last_attempt_at bigint,
    last_success_at bigint,
    last_error text
);


--
-- Name: orchestration_adapter_revisions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_adapter_revisions (
    id uuid NOT NULL,
    adapter_id uuid NOT NULL,
    revision bigint NOT NULL,
    kind_version text NOT NULL,
    configuration text NOT NULL,
    identity_configuration text NOT NULL,
    created_at bigint NOT NULL,
    actor_id uuid,
    transport text DEFAULT 'webhook'::text NOT NULL,
    authentication text DEFAULT '{"kind":"secrets","secret_bindings":{}}'::text NOT NULL,
    schema_digest text
);


--
-- Name: orchestration_adapters; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_adapters (
    id uuid NOT NULL,
    org_id uuid,
    name text NOT NULL,
    kind text NOT NULL,
    current_revision bigint NOT NULL,
    enabled boolean NOT NULL,
    endpoint_identity text NOT NULL,
    has_admitted_binding boolean DEFAULT false NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: orchestration_bindings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_bindings (
    id uuid NOT NULL,
    admission_id uuid NOT NULL,
    generation bigint NOT NULL,
    pipeline_revision bigint NOT NULL,
    pipeline_digest text NOT NULL,
    policy text NOT NULL,
    status text NOT NULL,
    current_phase text,
    current_attempt bigint DEFAULT 0 NOT NULL,
    current_epoch bigint DEFAULT 0 NOT NULL,
    restart_member text,
    resume_existing_epoch boolean DEFAULT false NOT NULL,
    subject_revision text,
    resources text DEFAULT 'null'::text NOT NULL,
    budgets text DEFAULT '{}'::text NOT NULL,
    last_reduced_sequence bigint DEFAULT 0 NOT NULL,
    version bigint DEFAULT 0 NOT NULL,
    reducer_lease_owner text,
    reducer_leased_until bigint,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    finished_at bigint,
    adapter_id uuid,
    adapter_revision bigint
);


--
-- Name: orchestration_commands; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_commands (
    id uuid NOT NULL,
    binding_id uuid NOT NULL,
    epoch bigint NOT NULL,
    command_type text NOT NULL,
    operation_key text NOT NULL,
    payload text NOT NULL,
    status text NOT NULL,
    attempts bigint DEFAULT 0 NOT NULL,
    claimed_by text,
    claimed_until bigint,
    result text DEFAULT 'null'::text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: orchestration_correlation_aliases; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_correlation_aliases (
    id uuid NOT NULL,
    binding_id uuid NOT NULL,
    org_scope text NOT NULL,
    source text NOT NULL,
    scope text NOT NULL,
    correlation_key text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: orchestration_debug_controls; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_debug_controls (
    pipeline_id uuid NOT NULL,
    paused boolean NOT NULL,
    steps bigint NOT NULL
);


--
-- Name: orchestration_epochs; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_epochs (
    id uuid NOT NULL,
    binding_id uuid NOT NULL,
    epoch bigint NOT NULL,
    pipeline_run_id uuid,
    start_member text,
    parameters text NOT NULL,
    status text NOT NULL,
    reason text NOT NULL,
    created_at bigint NOT NULL,
    started_at bigint,
    finished_at bigint
);


--
-- Name: orchestration_event_reductions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_event_reductions (
    id uuid NOT NULL,
    binding_id uuid NOT NULL,
    inbox_event_id uuid NOT NULL,
    sequence bigint NOT NULL,
    matched_intents text NOT NULL,
    winner text,
    suppressed_intents text NOT NULL,
    binding_version bigint NOT NULL,
    disposition text NOT NULL,
    detail text NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: orchestration_evidence; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_evidence (
    id uuid NOT NULL,
    binding_id uuid NOT NULL,
    epoch bigint,
    kind text NOT NULL,
    subject_revision text,
    payload text NOT NULL,
    source_event_id uuid,
    created_at bigint NOT NULL
);


--
-- Name: orchestration_pending_intents; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.orchestration_pending_intents (
    id uuid NOT NULL,
    binding_id uuid NOT NULL,
    intent text NOT NULL,
    priority bigint NOT NULL,
    source_event_ids text NOT NULL,
    latest_payload text NOT NULL,
    wake_at bigint NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: org_resource_groups; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.org_resource_groups (
    org_id uuid NOT NULL,
    backend text NOT NULL,
    kind text NOT NULL,
    desired bigint NOT NULL,
    dedicated boolean DEFAULT true NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: org_usage_ledger; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.org_usage_ledger (
    id uuid NOT NULL,
    org_id uuid NOT NULL,
    backend text NOT NULL,
    kind text NOT NULL,
    node_count bigint NOT NULL,
    sampled_at bigint NOT NULL
);


--
-- Name: organizations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.organizations (
    id uuid NOT NULL,
    name text NOT NULL,
    slug text NOT NULL,
    disabled boolean NOT NULL,
    max_nodes_json text DEFAULT '{}'::text NOT NULL,
    max_monthly_cents bigint DEFAULT 0 NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: pipeline_member_attempts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.pipeline_member_attempts (
    id uuid NOT NULL,
    pipeline_run_id uuid NOT NULL,
    member_key text NOT NULL,
    workflow_id uuid NOT NULL,
    attempt bigint NOT NULL,
    workflow_run_id uuid,
    status text NOT NULL,
    parameters text DEFAULT '{}'::text NOT NULL,
    result text DEFAULT 'null'::text NOT NULL,
    message text,
    created_at bigint NOT NULL,
    started_at bigint,
    finished_at bigint
);


--
-- Name: pipeline_revisions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.pipeline_revisions (
    id uuid NOT NULL,
    pipeline_id uuid NOT NULL,
    revision bigint NOT NULL,
    digest text NOT NULL,
    name text NOT NULL,
    description text,
    graph text NOT NULL,
    concurrency text NOT NULL,
    defaults text NOT NULL,
    metadata text NOT NULL,
    source text DEFAULT 'api'::text NOT NULL,
    actor_id uuid,
    actor_kind text DEFAULT 'unknown'::text NOT NULL,
    note text,
    created_at bigint NOT NULL
);


--
-- Name: pipeline_runs; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.pipeline_runs (
    id uuid NOT NULL,
    pipeline_id uuid NOT NULL,
    pipeline_snapshot text,
    status text NOT NULL,
    parameters text DEFAULT '{}'::text NOT NULL,
    state text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL,
    started_at bigint,
    finished_at bigint,
    message text,
    trigger_source_kind text,
    trigger_actor_type text,
    trigger_actor_replica_id uuid,
    trigger_actor_display_name text,
    trigger_metadata text DEFAULT '{}'::text NOT NULL,
    orchestration_binding_id uuid,
    execution_epoch bigint,
    start_member text
);


--
-- Name: pipeline_trigger_firings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.pipeline_trigger_firings (
    id uuid NOT NULL,
    trigger_id uuid NOT NULL,
    fire_key text NOT NULL,
    pipeline_run_id uuid,
    scheduler_id text NOT NULL,
    created_at bigint NOT NULL,
    outcome text DEFAULT 'fired'::text NOT NULL
);


--
-- Name: pipeline_triggers; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.pipeline_triggers (
    id uuid NOT NULL,
    pipeline_id uuid NOT NULL,
    kind text NOT NULL,
    enabled boolean NOT NULL,
    configuration text DEFAULT '{}'::text NOT NULL,
    next_execution bigint,
    blackout_start bigint,
    blackout_end bigint,
    metadata text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: pipelines; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.pipelines (
    id uuid NOT NULL,
    name text NOT NULL,
    description text,
    workflow_ids text DEFAULT '[]'::text NOT NULL,
    defaults text DEFAULT '{}'::text NOT NULL,
    metadata text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    org_id uuid,
    member_failure_modes text,
    graph text DEFAULT '{"version":0,"members":[],"links":[],"joins":{}}'::text NOT NULL,
    concurrency text DEFAULT '{"max_concurrent_runs":0,"on_conflict":"allow"}'::text NOT NULL,
    resource_key text,
    namespace text,
    enabled boolean DEFAULT true NOT NULL
);


--
-- Name: replica_provider_registrations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.replica_provider_registrations (
    replica_id uuid NOT NULL,
    provider_name text NOT NULL,
    provider_json text DEFAULT '{}'::text NOT NULL,
    first_registered_at bigint NOT NULL,
    last_registered_at bigint NOT NULL,
    last_heartbeat_at bigint NOT NULL
);


--
-- Name: replica_samples; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.replica_samples (
    id uuid NOT NULL,
    replica_id uuid NOT NULL,
    sampled_at bigint NOT NULL,
    data text DEFAULT '{}'::text NOT NULL
);


--
-- Name: replicas; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.replicas (
    replica_id uuid NOT NULL,
    replica_type text NOT NULL,
    instance_id text NOT NULL,
    runtime_id text NOT NULL,
    status text DEFAULT 'live'::text NOT NULL,
    display_name text,
    host text,
    port bigint,
    base_path text,
    observed_ip text,
    attributes text DEFAULT '{}'::text NOT NULL,
    first_seen_at bigint NOT NULL,
    last_heartbeat_at bigint NOT NULL,
    last_seen_at bigint NOT NULL,
    offline_at bigint,
    version text,
    registered_by_principal_id uuid,
    registered_by_kind text,
    registered_by_org_id uuid,
    kicked_at bigint
);


--
-- Name: resource_grants; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.resource_grants (
    id uuid NOT NULL,
    resource_type text NOT NULL,
    resource_id uuid NOT NULL,
    principal_type text NOT NULL,
    principal_id uuid NOT NULL,
    permission text NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: resource_ownership; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.resource_ownership (
    resource_type text NOT NULL,
    resource_id uuid NOT NULL,
    tenant_scope_kind text NOT NULL,
    tenant_scope_id uuid,
    owner_scope_kind text NOT NULL,
    owner_scope_id uuid,
    created_by uuid,
    authz_version bigint DEFAULT 1 NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    CONSTRAINT resource_ownership_check CHECK ((((tenant_scope_kind = 'platform'::text) AND (tenant_scope_id IS NULL)) OR ((tenant_scope_kind <> 'platform'::text) AND (tenant_scope_id IS NOT NULL)))),
    CONSTRAINT resource_ownership_check1 CHECK ((((owner_scope_kind = 'platform'::text) AND (owner_scope_id IS NULL)) OR ((owner_scope_kind <> 'platform'::text) AND (owner_scope_id IS NOT NULL)))),
    CONSTRAINT resource_ownership_owner_scope_kind_check CHECK ((owner_scope_kind = ANY (ARRAY['platform'::text, 'organization'::text, 'team'::text, 'user'::text]))),
    CONSTRAINT resource_ownership_platform_owner_check CHECK (((tenant_scope_kind <> 'platform'::text) OR (owner_scope_kind = 'platform'::text))),
    CONSTRAINT resource_ownership_resource_type_check CHECK ((resource_type = ANY (ARRAY['workflow'::text, 'pipeline'::text, 'function_package'::text, 'console_session'::text, 'setting'::text, 'execution_profile'::text, 'orchestration_adapter'::text, 'library_file'::text, 'notification_policy'::text, 'workspace'::text]))),
    CONSTRAINT resource_ownership_tenant_scope_check CHECK ((tenant_scope_kind = ANY (ARRAY['platform'::text, 'organization'::text]))),
    CONSTRAINT resource_ownership_tenant_scope_kind_check CHECK ((tenant_scope_kind = ANY (ARRAY['platform'::text, 'organization'::text, 'team'::text, 'user'::text])))
);


--
-- Name: role_assignments; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.role_assignments (
    principal_kind text NOT NULL,
    principal_id uuid NOT NULL,
    scope_key text NOT NULL,
    role text NOT NULL,
    created_by uuid,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    CONSTRAINT human_platform_role CHECK (((principal_kind <> 'user'::text) OR (scope_key <> 'platform'::text) OR (role = 'admin'::text))),
    CONSTRAINT role_assignments_check CHECK ((((scope_key = 'platform'::text) AND (role = ANY (ARRAY['member'::text, 'auditor'::text, 'operator'::text, 'admin'::text]))) OR ((scope_key <> 'platform'::text) AND (role = ANY (ARRAY['member'::text, 'operator'::text, 'admin'::text, 'owner'::text]))))),
    CONSTRAINT role_assignments_principal_kind_check CHECK ((principal_kind = ANY (ARRAY['user'::text, 'service'::text]))),
    CONSTRAINT role_assignments_scope_key_check CHECK (((scope_key = 'platform'::text) OR (scope_key ~~ 'organization:%'::text) OR (scope_key ~~ 'team:%'::text)))
);


--
-- Name: service_accounts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.service_accounts (
    id uuid NOT NULL,
    name text NOT NULL,
    disabled boolean NOT NULL,
    created_by uuid,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: settings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.settings (
    kind text NOT NULL,
    scope text NOT NULL,
    name text NOT NULL,
    value bytea NOT NULL,
    updated_at bigint NOT NULL,
    id uuid,
    org_id uuid
);


--
-- Name: teams; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.teams (
    id uuid NOT NULL,
    name text NOT NULL,
    created_at bigint NOT NULL,
    scope_kind text DEFAULT 'platform'::text NOT NULL,
    scope_id uuid,
    CONSTRAINT teams_scope_check CHECK ((((scope_kind = 'platform'::text) AND (scope_id IS NULL)) OR ((scope_kind = 'organization'::text) AND (scope_id IS NOT NULL))))
);


--
-- Name: user_identities; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.user_identities (
    id uuid NOT NULL,
    user_id uuid NOT NULL,
    provider text NOT NULL,
    subject text NOT NULL,
    password_hash text,
    created_at bigint NOT NULL
);


--
-- Name: users; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.users (
    id uuid NOT NULL,
    username text NOT NULL,
    email text,
    disabled boolean NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: workflow_ai_usage; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_ai_usage (
    event_id uuid NOT NULL,
    effect_id uuid NOT NULL,
    workflow_run_id uuid NOT NULL,
    workflow_id uuid NOT NULL,
    node_id text,
    attempt bigint NOT NULL,
    provider text NOT NULL,
    model text NOT NULL,
    input_tokens bigint NOT NULL,
    cached_input_tokens bigint NOT NULL,
    cache_creation_input_tokens bigint NOT NULL,
    output_tokens bigint NOT NULL,
    reasoning_tokens bigint NOT NULL,
    cost_microusd bigint,
    cost_source text,
    recorded_at bigint NOT NULL
);


--
-- Name: workflow_continuations; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_continuations (
    id uuid NOT NULL,
    workflow_run_id uuid NOT NULL,
    module_version bigint NOT NULL,
    continuation_json text NOT NULL,
    status text NOT NULL,
    version bigint DEFAULT 0 NOT NULL,
    ready_at bigint,
    claimed_by text,
    claimed_until bigint,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: workflow_cooldowns; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_cooldowns (
    name text NOT NULL,
    last_run_at bigint NOT NULL
);


--
-- Name: workflow_cursor_frames; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_cursor_frames (
    workflow_run_id uuid NOT NULL,
    cursor_id uuid NOT NULL,
    frame_kind text NOT NULL,
    "position" bigint DEFAULT 0 NOT NULL,
    node_id text,
    frame_json text NOT NULL
);


--
-- Name: workflow_effect_dispatches; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_effect_dispatches (
    id uuid NOT NULL,
    effect_id uuid NOT NULL,
    dedupe_key text NOT NULL,
    command_json text NOT NULL,
    attempts bigint DEFAULT 0 NOT NULL,
    published_at bigint,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    last_error text,
    claimed_by text,
    claimed_until bigint,
    available_at bigint DEFAULT 0 NOT NULL
);


--
-- Name: workflow_effect_output_events; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_effect_output_events (
    event_id uuid NOT NULL,
    effect_id uuid NOT NULL,
    attempt bigint NOT NULL,
    output_json text NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: workflow_effects; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_effects (
    id uuid NOT NULL,
    version bigint NOT NULL,
    continuation_id uuid NOT NULL,
    sequence bigint NOT NULL,
    attempt bigint DEFAULT 0 NOT NULL,
    request_json text NOT NULL,
    status text NOT NULL,
    result_json text,
    message text,
    idempotency_key text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    finished_at bigint,
    current_executor_replica_id uuid,
    last_executor_replica_id uuid
);


--
-- Name: workflow_files; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_files (
    id uuid NOT NULL,
    scope text NOT NULL,
    org_id uuid,
    owner_id uuid,
    workflow_run_id uuid,
    path text NOT NULL,
    name text NOT NULL,
    mime_type text NOT NULL,
    size_bytes bigint NOT NULL,
    sha256 text NOT NULL,
    uri text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    is_current boolean DEFAULT true NOT NULL,
    archived boolean DEFAULT false NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: workflow_journal_entries; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_journal_entries (
    id uuid NOT NULL,
    version bigint NOT NULL,
    workflow_run_id uuid NOT NULL,
    sequence bigint NOT NULL,
    continuation_id uuid,
    effect_id uuid,
    entry_json text NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: workflow_mutexes; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_mutexes (
    name text NOT NULL,
    holder_run_id uuid,
    holder_continuation_id uuid,
    acquired_at bigint,
    hold_deadline bigint,
    overdue_at bigint,
    updated_at bigint NOT NULL
);


--
-- Name: workflow_revisions; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_revisions (
    id uuid NOT NULL,
    workflow_id uuid NOT NULL,
    revision bigint NOT NULL,
    version text NOT NULL,
    name text NOT NULL,
    definition text NOT NULL,
    input_schema text NOT NULL,
    source text DEFAULT 'api'::text NOT NULL,
    actor_id uuid,
    actor_kind text DEFAULT 'unknown'::text NOT NULL,
    note text,
    created_at bigint NOT NULL,
    digest text DEFAULT ''::text NOT NULL,
    output_schema text
);


--
-- Name: workflow_run_cursors; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_run_cursors (
    workflow_run_id uuid NOT NULL,
    cursor_id uuid NOT NULL,
    "position" bigint NOT NULL,
    node_id text NOT NULL,
    forked_by text,
    suspended_by uuid,
    suspended_seconds bigint DEFAULT 0 NOT NULL,
    last_output_json text
);


--
-- Name: workflow_run_event_sources; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_run_event_sources (
    workflow_run_id uuid NOT NULL,
    node_id text NOT NULL,
    pending_event_json text
);


--
-- Name: workflow_run_frames; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_run_frames (
    workflow_run_id uuid NOT NULL,
    frame_kind text NOT NULL,
    frame_json text NOT NULL
);


--
-- Name: workflow_run_pending_interrupts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_run_pending_interrupts (
    workflow_run_id uuid NOT NULL,
    interrupt_id uuid NOT NULL,
    source text NOT NULL,
    payload_json text,
    cursor_id uuid,
    requested_at bigint NOT NULL
);


--
-- Name: workflow_runs; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_runs (
    id uuid NOT NULL,
    workflow_id uuid NOT NULL,
    workflow_snapshot text,
    status text NOT NULL,
    active_node_id text,
    parameters text NOT NULL,
    watch_fired boolean DEFAULT false NOT NULL,
    run_metadata_json text,
    extra_json text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL,
    started_at bigint,
    finished_at bigint,
    message text,
    name text,
    scheduler_claimed_by text,
    scheduler_claimed_until bigint,
    orchestration_version bigint DEFAULT 0 NOT NULL,
    trigger_source_kind text,
    trigger_actor_type text,
    trigger_actor_replica_id uuid,
    trigger_actor_display_name text,
    trigger_request_host text,
    trigger_request_ip text,
    trigger_metadata text DEFAULT '{}'::text NOT NULL,
    pipeline_run_id uuid,
    correlation_key character varying(255),
    state_version bigint DEFAULT 0 NOT NULL
);


--
-- Name: workflow_timer_interrupts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_timer_interrupts (
    workflow_run_id uuid NOT NULL,
    timer_id text NOT NULL,
    interval_seconds bigint NOT NULL,
    next_due_at bigint NOT NULL,
    CONSTRAINT workflow_timer_interrupts_interval_seconds_check CHECK ((interval_seconds > 0))
);


--
-- Name: workflow_trigger_firings; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_trigger_firings (
    id uuid NOT NULL,
    trigger_id uuid NOT NULL,
    fire_key text NOT NULL,
    workflow_run_id uuid,
    scheduler_id text NOT NULL,
    created_at bigint NOT NULL,
    outcome text DEFAULT 'fired'::text NOT NULL
);


--
-- Name: workflow_triggers; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_triggers (
    id uuid NOT NULL,
    workflow_id uuid NOT NULL,
    kind text NOT NULL,
    enabled boolean NOT NULL,
    configuration text DEFAULT '{}'::text NOT NULL,
    next_execution bigint,
    blackout_start bigint,
    blackout_end bigint,
    metadata text DEFAULT '{}'::text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL
);


--
-- Name: workflow_vm_modules; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflow_vm_modules (
    workflow_run_id uuid NOT NULL,
    version bigint NOT NULL,
    module_json text NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: workflows; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workflows (
    id uuid NOT NULL,
    name text NOT NULL,
    version text NOT NULL,
    enabled boolean NOT NULL,
    input_schema text NOT NULL,
    definition text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    namespace text,
    org_id uuid,
    resource_key text,
    output_schema text
);


--
-- Name: workspace_checkouts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_checkouts (
    id uuid NOT NULL,
    workspace_id uuid NOT NULL,
    effect_id uuid NOT NULL,
    attempt bigint NOT NULL,
    base_version bigint NOT NULL,
    writer bigint NOT NULL,
    fence bigint NOT NULL,
    leased_until bigint NOT NULL,
    checkout_json text NOT NULL
);


--
-- Name: workspace_downloads; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_downloads (
    id uuid NOT NULL,
    workspace_id uuid NOT NULL,
    version bigint NOT NULL,
    expires_at bigint NOT NULL,
    download_json text NOT NULL
);


--
-- Name: workspace_gc_objects; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_gc_objects (
    workspace_id uuid NOT NULL,
    fence bigint NOT NULL,
    object_id character varying(64) NOT NULL,
    pack_id character varying(128) NOT NULL,
    location_json text NOT NULL
);


--
-- Name: workspace_gc_state; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_gc_state (
    workspace_id uuid NOT NULL,
    token uuid NOT NULL,
    fence bigint DEFAULT 0 NOT NULL,
    lease_until bigint DEFAULT 0 NOT NULL,
    last_revision bigint DEFAULT 0 NOT NULL
);


--
-- Name: workspace_leases; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_leases (
    id uuid NOT NULL,
    admission_id uuid NOT NULL,
    generation bigint NOT NULL,
    scope text NOT NULL,
    attempt bigint NOT NULL,
    worker_instance_id text NOT NULL,
    worker_replica_id uuid,
    local_key text NOT NULL,
    requirements text NOT NULL,
    status text NOT NULL,
    version bigint NOT NULL,
    leased_until bigint NOT NULL,
    unavailable_since bigint,
    evidence text NOT NULL,
    created_at bigint NOT NULL,
    updated_at bigint NOT NULL,
    abandonment_notified_at bigint
);


--
-- Name: workspace_objects; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_objects (
    workspace_id uuid NOT NULL,
    object_id character varying(64) NOT NULL,
    pack_id character varying(128) NOT NULL,
    location_json text NOT NULL,
    created_at bigint NOT NULL
);


--
-- Name: workspace_pins; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_pins (
    workspace_id uuid NOT NULL,
    version bigint NOT NULL,
    workflow_run_id uuid NOT NULL
);


--
-- Name: workspace_readers; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_readers (
    id uuid NOT NULL,
    workspace_id uuid NOT NULL,
    version bigint NOT NULL,
    lease_until bigint NOT NULL
);


--
-- Name: workspace_receipts; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_receipts (
    id uuid NOT NULL,
    workspace_id uuid NOT NULL,
    checkout_id uuid NOT NULL,
    fence bigint NOT NULL,
    receipt_json text NOT NULL,
    created_at bigint NOT NULL,
    consumed bigint DEFAULT 0 NOT NULL
);


--
-- Name: workspace_retired_packs; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_retired_packs (
    workspace_id uuid NOT NULL,
    pack_id character varying(128) NOT NULL,
    delete_after bigint NOT NULL
);


--
-- Name: workspace_snapshots; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_snapshots (
    workflow_run_id uuid,
    workspace_id uuid NOT NULL,
    version bigint NOT NULL,
    effect_id uuid,
    attempt bigint,
    revision_id text NOT NULL,
    snapshot_json text NOT NULL,
    deleted_at bigint
);


--
-- Name: workspace_transfers; Type: TABLE; Schema: public; Owner: -
--

CREATE TABLE public.workspace_transfers (
    id uuid NOT NULL,
    workspace_id uuid NOT NULL,
    version bigint NOT NULL,
    importing bigint NOT NULL,
    state character varying(20) NOT NULL,
    token uuid NOT NULL,
    lease_until bigint DEFAULT 0 NOT NULL,
    progress bigint DEFAULT 0 NOT NULL,
    archive_uri text,
    error text,
    expires_at bigint NOT NULL,
    job_json text NOT NULL
);


--
-- Name: adapter_deliveries adapter_deliveries_adapter_id_delivery_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.adapter_deliveries
    ADD CONSTRAINT adapter_deliveries_adapter_id_delivery_key_key UNIQUE (adapter_id, delivery_key);


--
-- Name: adapter_deliveries adapter_deliveries_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.adapter_deliveries
    ADD CONSTRAINT adapter_deliveries_pkey PRIMARY KEY (id);


--
-- Name: adapter_inspection adapter_inspection_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.adapter_inspection
    ADD CONSTRAINT adapter_inspection_pkey PRIMARY KEY (adapter_id);


--
-- Name: agent_directives agent_directives_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.agent_directives
    ADD CONSTRAINT agent_directives_pkey PRIMARY KEY (directive_id);


--
-- Name: agent_enrollment_tokens agent_enrollment_tokens_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.agent_enrollment_tokens
    ADD CONSTRAINT agent_enrollment_tokens_pkey PRIMARY KEY (token_id);


--
-- Name: api_keys api_keys_key_prefix_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.api_keys
    ADD CONSTRAINT api_keys_key_prefix_key UNIQUE (key_prefix);


--
-- Name: api_keys api_keys_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.api_keys
    ADD CONSTRAINT api_keys_pkey PRIMARY KEY (id);


--
-- Name: archive_marks archive_marks_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.archive_marks
    ADD CONSTRAINT archive_marks_pkey PRIMARY KEY (id);


--
-- Name: archive_marks archive_marks_table_name_primary_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.archive_marks
    ADD CONSTRAINT archive_marks_table_name_primary_key_key UNIQUE (table_name, primary_key);


--
-- Name: audit_log audit_log_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.audit_log
    ADD CONSTRAINT audit_log_pkey PRIMARY KEY (id);


--
-- Name: auth_sessions auth_sessions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.auth_sessions
    ADD CONSTRAINT auth_sessions_pkey PRIMARY KEY (id);


--
-- Name: auth_sessions auth_sessions_refresh_token_hash_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.auth_sessions
    ADD CONSTRAINT auth_sessions_refresh_token_hash_key UNIQUE (refresh_token_hash);


--
-- Name: automation_records automation_records_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.automation_records
    ADD CONSTRAINT automation_records_pkey PRIMARY KEY (id);


--
-- Name: broker_ingress_messages broker_ingress_messages_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.broker_ingress_messages
    ADD CONSTRAINT broker_ingress_messages_pkey PRIMARY KEY (id);


--
-- Name: broker_ingress_messages broker_ingress_messages_scope_key_dedupe_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.broker_ingress_messages
    ADD CONSTRAINT broker_ingress_messages_scope_key_dedupe_key_key UNIQUE (scope_key, dedupe_key);


--
-- Name: broker_ingress_sessions broker_ingress_sessions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.broker_ingress_sessions
    ADD CONSTRAINT broker_ingress_sessions_pkey PRIMARY KEY (scope_key);


--
-- Name: broker_messages broker_messages_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.broker_messages
    ADD CONSTRAINT broker_messages_pkey PRIMARY KEY (id);


--
-- Name: calendar_subscriptions calendar_subscriptions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.calendar_subscriptions
    ADD CONSTRAINT calendar_subscriptions_pkey PRIMARY KEY (id);


--
-- Name: calendar_subscriptions calendar_subscriptions_token_hash_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.calendar_subscriptions
    ADD CONSTRAINT calendar_subscriptions_token_hash_key UNIQUE (token_hash);


--
-- Name: catalog_items catalog_items_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.catalog_items
    ADD CONSTRAINT catalog_items_pkey PRIMARY KEY (id);


--
-- Name: catalog_items catalog_items_uri_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.catalog_items
    ADD CONSTRAINT catalog_items_uri_key UNIQUE (uri);


--
-- Name: console_bindings console_bindings_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.console_bindings
    ADD CONSTRAINT console_bindings_pkey PRIMARY KEY (id);


--
-- Name: console_cells console_cells_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.console_cells
    ADD CONSTRAINT console_cells_pkey PRIMARY KEY (id);


--
-- Name: console_functions console_functions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.console_functions
    ADD CONSTRAINT console_functions_pkey PRIMARY KEY (id);


--
-- Name: console_sessions console_sessions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.console_sessions
    ADD CONSTRAINT console_sessions_pkey PRIMARY KEY (id);


--
-- Name: dead_letters dead_letters_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.dead_letters
    ADD CONSTRAINT dead_letters_pkey PRIMARY KEY (id);


--
-- Name: durable_workspaces durable_workspaces_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.durable_workspaces
    ADD CONSTRAINT durable_workspaces_pkey PRIMARY KEY (id);


--
-- Name: durable_workspaces durable_workspaces_tenant_key_workspace_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.durable_workspaces
    ADD CONSTRAINT durable_workspaces_tenant_key_workspace_key_key UNIQUE (tenant_key, workspace_key);


--
-- Name: execution_profile_agent_statuses execution_profile_agent_statuses_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.execution_profile_agent_statuses
    ADD CONSTRAINT execution_profile_agent_statuses_pkey PRIMARY KEY (profile_id, agent_id, config_digest);


--
-- Name: execution_profile_operations execution_profile_operations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.execution_profile_operations
    ADD CONSTRAINT execution_profile_operations_pkey PRIMARY KEY (id);


--
-- Name: execution_profile_revisions execution_profile_revisions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.execution_profile_revisions
    ADD CONSTRAINT execution_profile_revisions_pkey PRIMARY KEY (profile_id, revision);


--
-- Name: execution_profiles execution_profiles_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.execution_profiles
    ADD CONSTRAINT execution_profiles_pkey PRIMARY KEY (id);


--
-- Name: external_operations external_operations_binding_id_operation_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.external_operations
    ADD CONSTRAINT external_operations_binding_id_operation_key_key UNIQUE (binding_id, operation_key);


--
-- Name: external_operations external_operations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.external_operations
    ADD CONSTRAINT external_operations_pkey PRIMARY KEY (id);


--
-- Name: freeze_windows freeze_windows_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.freeze_windows
    ADD CONSTRAINT freeze_windows_pkey PRIMARY KEY (id);


--
-- Name: function_adapter_workflows function_adapter_workflows_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_adapter_workflows
    ADD CONSTRAINT function_adapter_workflows_pkey PRIMARY KEY (id);


--
-- Name: function_aliases function_aliases_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_aliases
    ADD CONSTRAINT function_aliases_pkey PRIMARY KEY (id);


--
-- Name: function_artifacts function_artifacts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_artifacts
    ADD CONSTRAINT function_artifacts_pkey PRIMARY KEY (digest);


--
-- Name: function_exports function_exports_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_exports
    ADD CONSTRAINT function_exports_pkey PRIMARY KEY (id);


--
-- Name: function_packages function_packages_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_packages
    ADD CONSTRAINT function_packages_pkey PRIMARY KEY (id);


--
-- Name: function_versions function_versions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_versions
    ADD CONSTRAINT function_versions_pkey PRIMARY KEY (id);


--
-- Name: gates gates_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.gates
    ADD CONSTRAINT gates_pkey PRIMARY KEY (id);


--
-- Name: idempotency_keys idempotency_keys_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.idempotency_keys
    ADD CONSTRAINT idempotency_keys_pkey PRIMARY KEY (id);


--
-- Name: idempotency_keys idempotency_keys_scope_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.idempotency_keys
    ADD CONSTRAINT idempotency_keys_scope_key_key UNIQUE (scope, key);


--
-- Name: ingress_admissions ingress_admissions_org_scope_scope_correlation_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ingress_admissions
    ADD CONSTRAINT ingress_admissions_org_scope_scope_correlation_key_key UNIQUE (org_scope, scope, correlation_key);


--
-- Name: ingress_admissions ingress_admissions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ingress_admissions
    ADD CONSTRAINT ingress_admissions_pkey PRIMARY KEY (id);


--
-- Name: ingress_control_events ingress_control_events_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ingress_control_events
    ADD CONSTRAINT ingress_control_events_pkey PRIMARY KEY (id);


--
-- Name: ingress_control_events ingress_control_events_target_kind_target_id_source_event_i_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ingress_control_events
    ADD CONSTRAINT ingress_control_events_target_kind_target_id_source_event_i_key UNIQUE (target_kind, target_id, source, event_id);


--
-- Name: ingress_control_gates ingress_control_gates_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ingress_control_gates
    ADD CONSTRAINT ingress_control_gates_pkey PRIMARY KEY (target_kind, target_id);


--
-- Name: ingress_events ingress_events_admission_id_sequence_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ingress_events
    ADD CONSTRAINT ingress_events_admission_id_sequence_key UNIQUE (admission_id, sequence);


--
-- Name: ingress_events ingress_events_admission_id_source_event_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ingress_events
    ADD CONSTRAINT ingress_events_admission_id_source_event_id_key UNIQUE (admission_id, source, event_id);


--
-- Name: ingress_events ingress_events_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ingress_events
    ADD CONSTRAINT ingress_events_pkey PRIMARY KEY (id);


--
-- Name: notification_conversations notification_conversations_org_scope_source_scope_correlati_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_conversations
    ADD CONSTRAINT notification_conversations_org_scope_source_scope_correlati_key UNIQUE (org_scope, source, scope, correlation_key);


--
-- Name: notification_conversations notification_conversations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_conversations
    ADD CONSTRAINT notification_conversations_pkey PRIMARY KEY (id);


--
-- Name: notification_deliveries notification_deliveries_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_deliveries
    ADD CONSTRAINT notification_deliveries_pkey PRIMARY KEY (id);


--
-- Name: notification_interactions notification_interactions_notification_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_interactions
    ADD CONSTRAINT notification_interactions_notification_id_key UNIQUE (notification_id);


--
-- Name: notification_interactions notification_interactions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_interactions
    ADD CONSTRAINT notification_interactions_pkey PRIMARY KEY (id);


--
-- Name: notification_policies notification_policies_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_policies
    ADD CONSTRAINT notification_policies_pkey PRIMARY KEY (id);


--
-- Name: notification_receipts notification_receipts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_receipts
    ADD CONSTRAINT notification_receipts_pkey PRIMARY KEY (notification_id, user_id);


--
-- Name: notifications notifications_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notifications
    ADD CONSTRAINT notifications_pkey PRIMARY KEY (id);


--
-- Name: orchestration_adapter_poll_dispatches orchestration_adapter_poll_dispatches_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_adapter_poll_dispatches
    ADD CONSTRAINT orchestration_adapter_poll_dispatches_pkey PRIMARY KEY (id);


--
-- Name: orchestration_adapter_polls orchestration_adapter_polls_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_adapter_polls
    ADD CONSTRAINT orchestration_adapter_polls_pkey PRIMARY KEY (adapter_id);


--
-- Name: orchestration_adapter_revisions orchestration_adapter_revisions_adapter_id_revision_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_adapter_revisions
    ADD CONSTRAINT orchestration_adapter_revisions_adapter_id_revision_key UNIQUE (adapter_id, revision);


--
-- Name: orchestration_adapter_revisions orchestration_adapter_revisions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_adapter_revisions
    ADD CONSTRAINT orchestration_adapter_revisions_pkey PRIMARY KEY (id);


--
-- Name: orchestration_adapters orchestration_adapters_endpoint_identity_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_adapters
    ADD CONSTRAINT orchestration_adapters_endpoint_identity_key UNIQUE (endpoint_identity);


--
-- Name: orchestration_adapters orchestration_adapters_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_adapters
    ADD CONSTRAINT orchestration_adapters_pkey PRIMARY KEY (id);


--
-- Name: orchestration_bindings orchestration_bindings_admission_id_generation_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_bindings
    ADD CONSTRAINT orchestration_bindings_admission_id_generation_key UNIQUE (admission_id, generation);


--
-- Name: orchestration_bindings orchestration_bindings_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_bindings
    ADD CONSTRAINT orchestration_bindings_pkey PRIMARY KEY (id);


--
-- Name: orchestration_commands orchestration_commands_binding_id_operation_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_commands
    ADD CONSTRAINT orchestration_commands_binding_id_operation_key_key UNIQUE (binding_id, operation_key);


--
-- Name: orchestration_commands orchestration_commands_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_commands
    ADD CONSTRAINT orchestration_commands_pkey PRIMARY KEY (id);


--
-- Name: orchestration_correlation_aliases orchestration_correlation_ali_org_scope_source_scope_correl_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_correlation_aliases
    ADD CONSTRAINT orchestration_correlation_ali_org_scope_source_scope_correl_key UNIQUE (org_scope, source, scope, correlation_key);


--
-- Name: orchestration_correlation_aliases orchestration_correlation_aliases_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_correlation_aliases
    ADD CONSTRAINT orchestration_correlation_aliases_pkey PRIMARY KEY (id);


--
-- Name: orchestration_debug_controls orchestration_debug_controls_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_debug_controls
    ADD CONSTRAINT orchestration_debug_controls_pkey PRIMARY KEY (pipeline_id);


--
-- Name: orchestration_epochs orchestration_epochs_binding_id_epoch_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_epochs
    ADD CONSTRAINT orchestration_epochs_binding_id_epoch_key UNIQUE (binding_id, epoch);


--
-- Name: orchestration_epochs orchestration_epochs_pipeline_run_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_epochs
    ADD CONSTRAINT orchestration_epochs_pipeline_run_id_key UNIQUE (pipeline_run_id);


--
-- Name: orchestration_epochs orchestration_epochs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_epochs
    ADD CONSTRAINT orchestration_epochs_pkey PRIMARY KEY (id);


--
-- Name: orchestration_event_reductions orchestration_event_reductions_binding_id_sequence_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_event_reductions
    ADD CONSTRAINT orchestration_event_reductions_binding_id_sequence_key UNIQUE (binding_id, sequence);


--
-- Name: orchestration_event_reductions orchestration_event_reductions_inbox_event_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_event_reductions
    ADD CONSTRAINT orchestration_event_reductions_inbox_event_id_key UNIQUE (inbox_event_id);


--
-- Name: orchestration_event_reductions orchestration_event_reductions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_event_reductions
    ADD CONSTRAINT orchestration_event_reductions_pkey PRIMARY KEY (id);


--
-- Name: orchestration_evidence orchestration_evidence_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_evidence
    ADD CONSTRAINT orchestration_evidence_pkey PRIMARY KEY (id);


--
-- Name: orchestration_pending_intents orchestration_pending_intents_binding_id_intent_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_pending_intents
    ADD CONSTRAINT orchestration_pending_intents_binding_id_intent_key UNIQUE (binding_id, intent);


--
-- Name: orchestration_pending_intents orchestration_pending_intents_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_pending_intents
    ADD CONSTRAINT orchestration_pending_intents_pkey PRIMARY KEY (id);


--
-- Name: org_resource_groups org_resource_groups_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.org_resource_groups
    ADD CONSTRAINT org_resource_groups_pkey PRIMARY KEY (org_id, backend, kind);


--
-- Name: org_usage_ledger org_usage_ledger_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.org_usage_ledger
    ADD CONSTRAINT org_usage_ledger_pkey PRIMARY KEY (id);


--
-- Name: organizations organizations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.organizations
    ADD CONSTRAINT organizations_pkey PRIMARY KEY (id);


--
-- Name: organizations organizations_slug_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.organizations
    ADD CONSTRAINT organizations_slug_key UNIQUE (slug);


--
-- Name: pipeline_member_attempts pipeline_member_attempts_pipeline_run_id_member_key_attempt_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_member_attempts
    ADD CONSTRAINT pipeline_member_attempts_pipeline_run_id_member_key_attempt_key UNIQUE (pipeline_run_id, member_key, attempt);


--
-- Name: pipeline_member_attempts pipeline_member_attempts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_member_attempts
    ADD CONSTRAINT pipeline_member_attempts_pkey PRIMARY KEY (id);


--
-- Name: pipeline_member_attempts pipeline_member_attempts_workflow_run_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_member_attempts
    ADD CONSTRAINT pipeline_member_attempts_workflow_run_id_key UNIQUE (workflow_run_id);


--
-- Name: pipeline_revisions pipeline_revisions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_revisions
    ADD CONSTRAINT pipeline_revisions_pkey PRIMARY KEY (id);


--
-- Name: pipeline_runs pipeline_runs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_runs
    ADD CONSTRAINT pipeline_runs_pkey PRIMARY KEY (id);


--
-- Name: pipeline_trigger_firings pipeline_trigger_firings_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_trigger_firings
    ADD CONSTRAINT pipeline_trigger_firings_pkey PRIMARY KEY (id);


--
-- Name: pipeline_trigger_firings pipeline_trigger_firings_trigger_id_fire_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_trigger_firings
    ADD CONSTRAINT pipeline_trigger_firings_trigger_id_fire_key_key UNIQUE (trigger_id, fire_key);


--
-- Name: pipeline_triggers pipeline_triggers_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_triggers
    ADD CONSTRAINT pipeline_triggers_pkey PRIMARY KEY (id);


--
-- Name: pipelines pipelines_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipelines
    ADD CONSTRAINT pipelines_pkey PRIMARY KEY (id);


--
-- Name: replica_provider_registrations replica_provider_registrations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.replica_provider_registrations
    ADD CONSTRAINT replica_provider_registrations_pkey PRIMARY KEY (replica_id, provider_name);


--
-- Name: replica_samples replica_samples_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.replica_samples
    ADD CONSTRAINT replica_samples_pkey PRIMARY KEY (id);


--
-- Name: replicas replicas_instance_id_runtime_id_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.replicas
    ADD CONSTRAINT replicas_instance_id_runtime_id_key UNIQUE (instance_id, runtime_id);


--
-- Name: replicas replicas_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.replicas
    ADD CONSTRAINT replicas_pkey PRIMARY KEY (replica_id);


--
-- Name: resource_grants resource_grants_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.resource_grants
    ADD CONSTRAINT resource_grants_pkey PRIMARY KEY (id);


--
-- Name: resource_grants resource_grants_resource_type_resource_id_principal_type_pr_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.resource_grants
    ADD CONSTRAINT resource_grants_resource_type_resource_id_principal_type_pr_key UNIQUE (resource_type, resource_id, principal_type, principal_id);


--
-- Name: resource_ownership resource_ownership_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.resource_ownership
    ADD CONSTRAINT resource_ownership_pkey PRIMARY KEY (resource_type, resource_id);


--
-- Name: role_assignments role_assignments_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.role_assignments
    ADD CONSTRAINT role_assignments_pkey PRIMARY KEY (principal_kind, principal_id, scope_key);


--
-- Name: service_accounts service_accounts_name_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.service_accounts
    ADD CONSTRAINT service_accounts_name_key UNIQUE (name);


--
-- Name: service_accounts service_accounts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.service_accounts
    ADD CONSTRAINT service_accounts_pkey PRIMARY KEY (id);


--
-- Name: teams teams_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.teams
    ADD CONSTRAINT teams_pkey PRIMARY KEY (id);


--
-- Name: user_identities user_identities_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.user_identities
    ADD CONSTRAINT user_identities_pkey PRIMARY KEY (id);


--
-- Name: user_identities user_identities_provider_subject_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.user_identities
    ADD CONSTRAINT user_identities_provider_subject_key UNIQUE (provider, subject);


--
-- Name: users users_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_pkey PRIMARY KEY (id);


--
-- Name: users users_username_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.users
    ADD CONSTRAINT users_username_key UNIQUE (username);


--
-- Name: workflow_ai_usage workflow_ai_usage_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_ai_usage
    ADD CONSTRAINT workflow_ai_usage_pkey PRIMARY KEY (event_id);


--
-- Name: workflow_continuations workflow_continuations_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_continuations
    ADD CONSTRAINT workflow_continuations_pkey PRIMARY KEY (id);


--
-- Name: workflow_cooldowns workflow_cooldowns_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_cooldowns
    ADD CONSTRAINT workflow_cooldowns_pkey PRIMARY KEY (name);


--
-- Name: workflow_cursor_frames workflow_cursor_frames_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_cursor_frames
    ADD CONSTRAINT workflow_cursor_frames_pkey PRIMARY KEY (workflow_run_id, cursor_id, frame_kind, "position");


--
-- Name: workflow_effect_dispatches workflow_effect_dispatches_dedupe_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_effect_dispatches
    ADD CONSTRAINT workflow_effect_dispatches_dedupe_key_key UNIQUE (dedupe_key);


--
-- Name: workflow_effect_dispatches workflow_effect_dispatches_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_effect_dispatches
    ADD CONSTRAINT workflow_effect_dispatches_pkey PRIMARY KEY (id);


--
-- Name: workflow_effect_output_events workflow_effect_output_events_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_effect_output_events
    ADD CONSTRAINT workflow_effect_output_events_pkey PRIMARY KEY (event_id);


--
-- Name: workflow_effects workflow_effects_continuation_id_sequence_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_effects
    ADD CONSTRAINT workflow_effects_continuation_id_sequence_key UNIQUE (continuation_id, sequence);


--
-- Name: workflow_effects workflow_effects_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_effects
    ADD CONSTRAINT workflow_effects_pkey PRIMARY KEY (id);


--
-- Name: workflow_files workflow_files_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_files
    ADD CONSTRAINT workflow_files_pkey PRIMARY KEY (id);


--
-- Name: workflow_journal_entries workflow_journal_entries_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_journal_entries
    ADD CONSTRAINT workflow_journal_entries_pkey PRIMARY KEY (id);


--
-- Name: workflow_journal_entries workflow_journal_entries_workflow_run_id_sequence_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_journal_entries
    ADD CONSTRAINT workflow_journal_entries_workflow_run_id_sequence_key UNIQUE (workflow_run_id, sequence);


--
-- Name: workflow_mutexes workflow_mutexes_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_mutexes
    ADD CONSTRAINT workflow_mutexes_pkey PRIMARY KEY (name);


--
-- Name: workflow_revisions workflow_revisions_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_revisions
    ADD CONSTRAINT workflow_revisions_pkey PRIMARY KEY (id);


--
-- Name: workflow_run_cursors workflow_run_cursors_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_run_cursors
    ADD CONSTRAINT workflow_run_cursors_pkey PRIMARY KEY (workflow_run_id, cursor_id);


--
-- Name: workflow_run_cursors workflow_run_cursors_workflow_run_id_position_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_run_cursors
    ADD CONSTRAINT workflow_run_cursors_workflow_run_id_position_key UNIQUE (workflow_run_id, "position");


--
-- Name: workflow_run_event_sources workflow_run_event_sources_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_run_event_sources
    ADD CONSTRAINT workflow_run_event_sources_pkey PRIMARY KEY (workflow_run_id, node_id);


--
-- Name: workflow_run_frames workflow_run_frames_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_run_frames
    ADD CONSTRAINT workflow_run_frames_pkey PRIMARY KEY (workflow_run_id, frame_kind);


--
-- Name: workflow_run_pending_interrupts workflow_run_pending_interrupts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_run_pending_interrupts
    ADD CONSTRAINT workflow_run_pending_interrupts_pkey PRIMARY KEY (workflow_run_id, interrupt_id);


--
-- Name: workflow_runs workflow_runs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_runs
    ADD CONSTRAINT workflow_runs_pkey PRIMARY KEY (id);


--
-- Name: workflow_timer_interrupts workflow_timer_interrupts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_timer_interrupts
    ADD CONSTRAINT workflow_timer_interrupts_pkey PRIMARY KEY (workflow_run_id, timer_id);


--
-- Name: workflow_trigger_firings workflow_trigger_firings_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_trigger_firings
    ADD CONSTRAINT workflow_trigger_firings_pkey PRIMARY KEY (id);


--
-- Name: workflow_trigger_firings workflow_trigger_firings_trigger_id_fire_key_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_trigger_firings
    ADD CONSTRAINT workflow_trigger_firings_trigger_id_fire_key_key UNIQUE (trigger_id, fire_key);


--
-- Name: workflow_triggers workflow_triggers_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_triggers
    ADD CONSTRAINT workflow_triggers_pkey PRIMARY KEY (id);


--
-- Name: workflow_vm_modules workflow_vm_modules_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_vm_modules
    ADD CONSTRAINT workflow_vm_modules_pkey PRIMARY KEY (workflow_run_id);


--
-- Name: workflows workflows_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflows
    ADD CONSTRAINT workflows_pkey PRIMARY KEY (id);


--
-- Name: workspace_checkouts workspace_checkouts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_checkouts
    ADD CONSTRAINT workspace_checkouts_pkey PRIMARY KEY (id);


--
-- Name: workspace_checkouts workspace_checkouts_workspace_id_effect_id_attempt_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_checkouts
    ADD CONSTRAINT workspace_checkouts_workspace_id_effect_id_attempt_key UNIQUE (workspace_id, effect_id, attempt);


--
-- Name: workspace_downloads workspace_downloads_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_downloads
    ADD CONSTRAINT workspace_downloads_pkey PRIMARY KEY (id);


--
-- Name: workspace_gc_objects workspace_gc_objects_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_gc_objects
    ADD CONSTRAINT workspace_gc_objects_pkey PRIMARY KEY (workspace_id, fence, object_id);


--
-- Name: workspace_gc_state workspace_gc_state_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_gc_state
    ADD CONSTRAINT workspace_gc_state_pkey PRIMARY KEY (workspace_id);


--
-- Name: workspace_leases workspace_leases_admission_id_generation_scope_attempt_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_leases
    ADD CONSTRAINT workspace_leases_admission_id_generation_scope_attempt_key UNIQUE (admission_id, generation, scope, attempt);


--
-- Name: workspace_leases workspace_leases_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_leases
    ADD CONSTRAINT workspace_leases_pkey PRIMARY KEY (id);


--
-- Name: workspace_objects workspace_objects_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_objects
    ADD CONSTRAINT workspace_objects_pkey PRIMARY KEY (workspace_id, object_id);


--
-- Name: workspace_pins workspace_pins_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_pins
    ADD CONSTRAINT workspace_pins_pkey PRIMARY KEY (workspace_id, version, workflow_run_id);


--
-- Name: workspace_readers workspace_readers_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_readers
    ADD CONSTRAINT workspace_readers_pkey PRIMARY KEY (id);


--
-- Name: workspace_receipts workspace_receipts_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_receipts
    ADD CONSTRAINT workspace_receipts_pkey PRIMARY KEY (id);


--
-- Name: workspace_retired_packs workspace_retired_packs_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_retired_packs
    ADD CONSTRAINT workspace_retired_packs_pkey PRIMARY KEY (workspace_id, pack_id);


--
-- Name: workspace_snapshots workspace_snapshots_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_snapshots
    ADD CONSTRAINT workspace_snapshots_pkey PRIMARY KEY (workspace_id, version);


--
-- Name: workspace_snapshots workspace_snapshots_workspace_id_effect_id_attempt_key; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_snapshots
    ADD CONSTRAINT workspace_snapshots_workspace_id_effect_id_attempt_key UNIQUE (workspace_id, effect_id, attempt);


--
-- Name: workspace_transfers workspace_transfers_pkey; Type: CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_transfers
    ADD CONSTRAINT workspace_transfers_pkey PRIMARY KEY (id);


--
-- Name: idx_adapter_deliveries_adapter_received; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_adapter_deliveries_adapter_received ON public.adapter_deliveries USING btree (adapter_id, received_at, id);


--
-- Name: idx_adapter_deliveries_adapter_state_received; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_adapter_deliveries_adapter_state_received ON public.adapter_deliveries USING btree (adapter_id, state, received_at, id);


--
-- Name: idx_adapter_deliveries_state; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_adapter_deliveries_state ON public.adapter_deliveries USING btree (state, received_at);


--
-- Name: idx_adapter_poll_dispatches_adapter; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_adapter_poll_dispatches_adapter ON public.orchestration_adapter_poll_dispatches USING btree (adapter_id, state);


--
-- Name: idx_adapter_poll_dispatches_adapter_created; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_adapter_poll_dispatches_adapter_created ON public.orchestration_adapter_poll_dispatches USING btree (adapter_id, created_at, id);


--
-- Name: idx_agent_directives_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_agent_directives_archive ON public.agent_directives USING btree (state, completed_at, issued_at);


--
-- Name: idx_agent_directives_due; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_agent_directives_due ON public.agent_directives USING btree (state, expires_at, claimed_at);


--
-- Name: idx_agent_directives_replica; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_agent_directives_replica ON public.agent_directives USING btree (replica_id, issued_at DESC);


--
-- Name: idx_agent_enrollment_tokens_expiry; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_agent_enrollment_tokens_expiry ON public.agent_enrollment_tokens USING btree (expires_at, consumed_at);


--
-- Name: idx_api_keys_principal; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_api_keys_principal ON public.api_keys USING btree (principal_kind, principal_id);


--
-- Name: idx_archive_marks_claim; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_archive_marks_claim ON public.archive_marks USING btree (status, archive_day, claimed_until);


--
-- Name: idx_archive_marks_completed; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_archive_marks_completed ON public.archive_marks USING btree (status, archived_at);


--
-- Name: idx_archive_marks_table_status; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_archive_marks_table_status ON public.archive_marks USING btree (table_name, status);


--
-- Name: idx_audit_log_action; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_audit_log_action ON public.audit_log USING btree (action);


--
-- Name: idx_audit_log_actor; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_audit_log_actor ON public.audit_log USING btree (actor_id);


--
-- Name: idx_audit_log_created; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_audit_log_created ON public.audit_log USING btree (created_at);


--
-- Name: idx_auth_sessions_expiry; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_auth_sessions_expiry ON public.auth_sessions USING btree (expires_at, revoked);


--
-- Name: idx_auth_sessions_user; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_auth_sessions_user ON public.auth_sessions USING btree (user_id);


--
-- Name: idx_automation_records_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_automation_records_archive ON public.automation_records USING btree (created_at, resolved_at);


--
-- Name: idx_automation_records_external_item; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_automation_records_external_item ON public.automation_records USING btree (external_item_id);


--
-- Name: idx_automation_records_type; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_automation_records_type ON public.automation_records USING btree (record_type);


--
-- Name: idx_automation_records_workflow_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_automation_records_workflow_run ON public.automation_records USING btree (workflow_run_id);


--
-- Name: idx_broker_ingress_messages_queue; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_broker_ingress_messages_queue ON public.broker_ingress_messages USING btree (scope_key, state, received_at, id);


--
-- Name: idx_broker_ingress_messages_resolved; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_broker_ingress_messages_resolved ON public.broker_ingress_messages USING btree (resolved_at, id);


--
-- Name: idx_broker_messages_adapter; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_broker_messages_adapter ON public.broker_messages USING btree (adapter_id, occurred_at);


--
-- Name: idx_broker_messages_channel; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_broker_messages_channel ON public.broker_messages USING btree (channel, occurred_at, id);


--
-- Name: idx_broker_messages_retention; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_broker_messages_retention ON public.broker_messages USING btree (occurred_at, id);


--
-- Name: idx_broker_messages_workflow; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_broker_messages_workflow ON public.broker_messages USING btree (workflow_run_id, occurred_at, id);


--
-- Name: idx_calendar_subscriptions_principal; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_calendar_subscriptions_principal ON public.calendar_subscriptions USING btree (principal_id);


--
-- Name: idx_catalog_items_type; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_catalog_items_type ON public.catalog_items USING btree (item_type);


--
-- Name: idx_console_bindings_cell; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_console_bindings_cell ON public.console_bindings USING btree (cell_id);


--
-- Name: idx_console_bindings_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_console_bindings_name ON public.console_bindings USING btree (session_id, name);


--
-- Name: idx_console_cells_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_console_cells_run ON public.console_cells USING btree (workflow_run_id);


--
-- Name: idx_console_cells_session; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_console_cells_session ON public.console_cells USING btree (session_id, "position");


--
-- Name: idx_console_functions_cell; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_console_functions_cell ON public.console_functions USING btree (cell_id);


--
-- Name: idx_console_functions_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_console_functions_name ON public.console_functions USING btree (session_id, name);


--
-- Name: idx_console_sessions_created_by; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_console_sessions_created_by ON public.console_sessions USING btree (created_by);


--
-- Name: idx_console_sessions_org; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_console_sessions_org ON public.console_sessions USING btree (org_id);


--
-- Name: idx_dead_letters_channel; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_dead_letters_channel ON public.dead_letters USING btree (channel);


--
-- Name: idx_dead_letters_created; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_dead_letters_created ON public.dead_letters USING btree (created_at);


--
-- Name: idx_execution_profile_agent_statuses_current; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_execution_profile_agent_statuses_current ON public.execution_profile_agent_statuses USING btree (profile_id, config_digest, last_seen_at DESC);


--
-- Name: idx_execution_profile_operations_latest; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_execution_profile_operations_latest ON public.execution_profile_operations USING btree (profile_id, config_digest, requested_at DESC);


--
-- Name: idx_execution_profile_operations_one_active; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_execution_profile_operations_one_active ON public.execution_profile_operations USING btree (profile_id, config_digest, active_key);


--
-- Name: idx_execution_profile_operations_pending; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_execution_profile_operations_pending ON public.execution_profile_operations USING btree (state, requested_at);


--
-- Name: idx_execution_profiles_org_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_execution_profiles_org_name ON public.execution_profiles USING btree (org_id, name);


--
-- Name: idx_execution_profiles_platform_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_execution_profiles_platform_name ON public.execution_profiles USING btree (name) WHERE (org_id IS NULL);


--
-- Name: idx_external_operations_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_external_operations_archive ON public.external_operations USING btree (status, created_at, binding_id, id);


--
-- Name: idx_external_operations_effect; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_external_operations_effect ON public.external_operations USING btree (effect_id);


--
-- Name: idx_external_operations_status; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_external_operations_status ON public.external_operations USING btree (binding_id, status, updated_at);


--
-- Name: idx_freeze_windows_active; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_freeze_windows_active ON public.freeze_windows USING btree (enabled, starts_at, ends_at);


--
-- Name: idx_freeze_windows_workflow; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_freeze_windows_workflow ON public.freeze_windows USING btree (workflow_id);


--
-- Name: idx_function_adapter_export; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_function_adapter_export ON public.function_adapter_workflows USING btree (export_id);


--
-- Name: idx_function_adapter_workflow; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_function_adapter_workflow ON public.function_adapter_workflows USING btree (workflow_id);


--
-- Name: idx_function_aliases_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_function_aliases_name ON public.function_aliases USING btree (package_id, name);


--
-- Name: idx_function_aliases_version; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_function_aliases_version ON public.function_aliases USING btree (version_id);


--
-- Name: idx_function_exports_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_function_exports_name ON public.function_exports USING btree (version_id, name);


--
-- Name: idx_function_packages_archived; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_function_packages_archived ON public.function_packages USING btree (archived_at);


--
-- Name: idx_function_packages_identity; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_function_packages_identity ON public.function_packages USING btree (identity_key);


--
-- Name: idx_function_packages_org; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_function_packages_org ON public.function_packages USING btree (org_id);


--
-- Name: idx_function_versions_artifact; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_function_versions_artifact ON public.function_versions USING btree (artifact_digest);


--
-- Name: idx_function_versions_seq; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_function_versions_seq ON public.function_versions USING btree (package_id, version);


--
-- Name: idx_gates_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_gates_archive ON public.gates USING btree (created_at, resolved_at);


--
-- Name: idx_gates_status; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_gates_status ON public.gates USING btree (status);


--
-- Name: idx_gates_workflow_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_gates_workflow_run ON public.gates USING btree (workflow_run_id);


--
-- Name: idx_ingress_admissions_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ingress_admissions_archive ON public.ingress_admissions USING btree (status, created_at, id);


--
-- Name: idx_ingress_admissions_pipeline; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ingress_admissions_pipeline ON public.ingress_admissions USING btree (pipeline_id);


--
-- Name: idx_ingress_admissions_workflow; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ingress_admissions_workflow ON public.ingress_admissions USING btree (workflow_id);


--
-- Name: idx_ingress_control_events_queue; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ingress_control_events_queue ON public.ingress_control_events USING btree (target_kind, target_id, state, received_at, id);


--
-- Name: idx_ingress_control_events_scope; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ingress_control_events_scope ON public.ingress_control_events USING btree (owner_scope_kind, owner_scope_id, received_at);


--
-- Name: idx_ingress_events_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ingress_events_archive ON public.ingress_events USING btree (received_at, admission_id, id);


--
-- Name: idx_ingress_events_fifo; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_ingress_events_fifo ON public.ingress_events USING btree (admission_id, queue_state, sequence);


--
-- Name: idx_notification_conversations_delivery; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_conversations_delivery ON public.notification_conversations USING btree (delivery_id);


--
-- Name: idx_notification_conversations_interaction; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_conversations_interaction ON public.notification_conversations USING btree (interaction_id, created_at);


--
-- Name: idx_notification_deliveries_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_deliveries_archive ON public.notification_deliveries USING btree (status, created_at);


--
-- Name: idx_notification_deliveries_claim; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_deliveries_claim ON public.notification_deliveries USING btree (published_at, claimed_until, updated_at);


--
-- Name: idx_notification_deliveries_dedupe; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_notification_deliveries_dedupe ON public.notification_deliveries USING btree (dedupe_key) WHERE (dedupe_key IS NOT NULL);


--
-- Name: idx_notification_deliveries_notification; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_deliveries_notification ON public.notification_deliveries USING btree (notification_id);


--
-- Name: idx_notification_deliveries_status; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_deliveries_status ON public.notification_deliveries USING btree (status, created_at);


--
-- Name: idx_notification_deliveries_workflow_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_deliveries_workflow_run ON public.notification_deliveries USING btree (workflow_run_id);


--
-- Name: idx_notification_interactions_resolved_by; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_interactions_resolved_by ON public.notification_interactions USING btree (resolved_by);


--
-- Name: idx_notification_policies_lookup; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_policies_lookup ON public.notification_policies USING btree (enabled, event, workflow_id);


--
-- Name: idx_notification_policies_org; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_policies_org ON public.notification_policies USING btree (org_id, workflow_id);


--
-- Name: idx_notification_policies_workflow; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_policies_workflow ON public.notification_policies USING btree (workflow_id);


--
-- Name: idx_notification_receipts_user; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notification_receipts_user ON public.notification_receipts USING btree (user_id, dismissed_at, read_at);


--
-- Name: idx_notifications_dedupe_key; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_notifications_dedupe_key ON public.notifications USING btree (dedupe_key);


--
-- Name: idx_notifications_org_created; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notifications_org_created ON public.notifications USING btree (org_id, created_at DESC);


--
-- Name: idx_notifications_unread; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_notifications_unread ON public.notifications USING btree (read_at, created_at DESC);


--
-- Name: idx_orchestration_adapter_org_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_orchestration_adapter_org_name ON public.orchestration_adapters USING btree (org_id, name) WHERE (org_id IS NOT NULL);


--
-- Name: idx_orchestration_adapter_platform_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_orchestration_adapter_platform_name ON public.orchestration_adapters USING btree (name) WHERE (org_id IS NULL);


--
-- Name: idx_orchestration_adapter_polls_due; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_adapter_polls_due ON public.orchestration_adapter_polls USING btree (next_poll_at, claimed_until);


--
-- Name: idx_orchestration_aliases_binding; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_aliases_binding ON public.orchestration_correlation_aliases USING btree (binding_id, created_at);


--
-- Name: idx_orchestration_bindings_adapter; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_bindings_adapter ON public.orchestration_bindings USING btree (adapter_id, adapter_revision);


--
-- Name: idx_orchestration_bindings_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_bindings_archive ON public.orchestration_bindings USING btree (status, created_at, id);


--
-- Name: idx_orchestration_bindings_claim; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_bindings_claim ON public.orchestration_bindings USING btree (status, reducer_leased_until, updated_at);


--
-- Name: idx_orchestration_commands_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_commands_archive ON public.orchestration_commands USING btree (status, created_at, binding_id, id);


--
-- Name: idx_orchestration_commands_claim; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_commands_claim ON public.orchestration_commands USING btree (status, claimed_until, created_at);


--
-- Name: idx_orchestration_epochs_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_epochs_archive ON public.orchestration_epochs USING btree (created_at, binding_id, id);


--
-- Name: idx_orchestration_evidence_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_evidence_archive ON public.orchestration_evidence USING btree (created_at, binding_id, id);


--
-- Name: idx_orchestration_evidence_binding; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_evidence_binding ON public.orchestration_evidence USING btree (binding_id, created_at);


--
-- Name: idx_orchestration_evidence_source_event; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_evidence_source_event ON public.orchestration_evidence USING btree (source_event_id);


--
-- Name: idx_orchestration_intents_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_intents_archive ON public.orchestration_pending_intents USING btree (created_at, binding_id, id);


--
-- Name: idx_orchestration_pending_wake; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_pending_wake ON public.orchestration_pending_intents USING btree (wake_at);


--
-- Name: idx_orchestration_reductions_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_orchestration_reductions_archive ON public.orchestration_event_reductions USING btree (created_at, binding_id, id);


--
-- Name: idx_org_usage_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_org_usage_archive ON public.org_usage_ledger USING btree (sampled_at, id);


--
-- Name: idx_org_usage_org_time; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_org_usage_org_time ON public.org_usage_ledger USING btree (org_id, sampled_at);


--
-- Name: idx_org_usage_unique; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_org_usage_unique ON public.org_usage_ledger USING btree (org_id, backend, kind, sampled_at);


--
-- Name: idx_pipeline_member_attempts_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipeline_member_attempts_archive ON public.pipeline_member_attempts USING btree (created_at, pipeline_run_id, id);


--
-- Name: idx_pipeline_member_attempts_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipeline_member_attempts_run ON public.pipeline_member_attempts USING btree (pipeline_run_id, member_key, attempt);


--
-- Name: idx_pipeline_revisions_created; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipeline_revisions_created ON public.pipeline_revisions USING btree (pipeline_id, created_at);


--
-- Name: idx_pipeline_revisions_seq; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_pipeline_revisions_seq ON public.pipeline_revisions USING btree (pipeline_id, revision);


--
-- Name: idx_pipeline_runs_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipeline_runs_archive ON public.pipeline_runs USING btree (status, created_at);


--
-- Name: idx_pipeline_runs_orchestration; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_pipeline_runs_orchestration ON public.pipeline_runs USING btree (orchestration_binding_id, execution_epoch);


--
-- Name: idx_pipeline_runs_pipeline; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipeline_runs_pipeline ON public.pipeline_runs USING btree (pipeline_id);


--
-- Name: idx_pipeline_runs_status; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipeline_runs_status ON public.pipeline_runs USING btree (status);


--
-- Name: idx_pipeline_trigger_firings_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipeline_trigger_firings_archive ON public.pipeline_trigger_firings USING btree (created_at, id);


--
-- Name: idx_pipeline_trigger_firings_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipeline_trigger_firings_run ON public.pipeline_trigger_firings USING btree (pipeline_run_id);


--
-- Name: idx_pipeline_triggers_due; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipeline_triggers_due ON public.pipeline_triggers USING btree (enabled, kind, next_execution);


--
-- Name: idx_pipeline_triggers_pipeline; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipeline_triggers_pipeline ON public.pipeline_triggers USING btree (pipeline_id);


--
-- Name: idx_pipelines_org; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipelines_org ON public.pipelines USING btree (org_id);


--
-- Name: idx_pipelines_resource_key; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_pipelines_resource_key ON public.pipelines USING btree (resource_key);


--
-- Name: idx_replica_provider_registrations_replica; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_replica_provider_registrations_replica ON public.replica_provider_registrations USING btree (replica_id);


--
-- Name: idx_replica_samples_replica; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_replica_samples_replica ON public.replica_samples USING btree (replica_id, sampled_at);


--
-- Name: idx_replicas_instance; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_replicas_instance ON public.replicas USING btree (instance_id, runtime_id);


--
-- Name: idx_replicas_owner_kicked; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_replicas_owner_kicked ON public.replicas USING btree (registered_by_principal_id, kicked_at);


--
-- Name: idx_replicas_type_status; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_replicas_type_status ON public.replicas USING btree (replica_type, status, last_heartbeat_at);


--
-- Name: idx_resource_grants_principal; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_resource_grants_principal ON public.resource_grants USING btree (principal_type, principal_id);


--
-- Name: idx_resource_grants_resource; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_resource_grants_resource ON public.resource_grants USING btree (resource_type, resource_id);


--
-- Name: idx_resource_ownership_owner; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_resource_ownership_owner ON public.resource_ownership USING btree (owner_scope_kind, owner_scope_id);


--
-- Name: idx_resource_ownership_tenant; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_resource_ownership_tenant ON public.resource_ownership USING btree (tenant_scope_kind, tenant_scope_id);


--
-- Name: idx_role_assignments_principal; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_role_assignments_principal ON public.role_assignments USING btree (principal_kind, principal_id);


--
-- Name: idx_role_assignments_scope; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_role_assignments_scope ON public.role_assignments USING btree (scope_key);


--
-- Name: idx_settings_id; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_settings_id ON public.settings USING btree (id);


--
-- Name: idx_settings_org_alias; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_settings_org_alias ON public.settings USING btree (org_id, kind, scope, name) WHERE (org_id IS NOT NULL);


--
-- Name: idx_settings_platform_alias; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_settings_platform_alias ON public.settings USING btree (kind, scope, name) WHERE (org_id IS NULL);


--
-- Name: idx_teams_organization_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_teams_organization_name ON public.teams USING btree (scope_id, name) WHERE (scope_kind = 'organization'::text);


--
-- Name: idx_teams_platform_name; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_teams_platform_name ON public.teams USING btree (name) WHERE (scope_kind = 'platform'::text);


--
-- Name: idx_user_identities_user; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_user_identities_user ON public.user_identities USING btree (user_id);


--
-- Name: idx_workflow_ai_usage_effect; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_ai_usage_effect ON public.workflow_ai_usage USING btree (effect_id);


--
-- Name: idx_workflow_ai_usage_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_ai_usage_run ON public.workflow_ai_usage USING btree (workflow_run_id, recorded_at);


--
-- Name: idx_workflow_ai_usage_workflow; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_ai_usage_workflow ON public.workflow_ai_usage USING btree (workflow_id, recorded_at);


--
-- Name: idx_workflow_continuations_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_continuations_run ON public.workflow_continuations USING btree (workflow_run_id, created_at);


--
-- Name: idx_workflow_continuations_runnable; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_continuations_runnable ON public.workflow_continuations USING btree (status, ready_at, id);


--
-- Name: idx_workflow_cooldowns_retention; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_cooldowns_retention ON public.workflow_cooldowns USING btree (last_run_at);


--
-- Name: idx_workflow_cursor_frames_kind; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_cursor_frames_kind ON public.workflow_cursor_frames USING btree (workflow_run_id, frame_kind, node_id);


--
-- Name: idx_workflow_effect_dispatches_effect; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_effect_dispatches_effect ON public.workflow_effect_dispatches USING btree (effect_id);


--
-- Name: idx_workflow_effect_dispatches_pending; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_effect_dispatches_pending ON public.workflow_effect_dispatches USING btree (published_at, available_at, created_at, id);


--
-- Name: idx_workflow_effect_output_effect; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_effect_output_effect ON public.workflow_effect_output_events USING btree (effect_id, created_at, event_id);


--
-- Name: idx_workflow_effects_current_executor; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_effects_current_executor ON public.workflow_effects USING btree (current_executor_replica_id);


--
-- Name: idx_workflow_effects_pending; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_effects_pending ON public.workflow_effects USING btree (status, created_at, id);


--
-- Name: idx_workflow_files_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_files_archive ON public.workflow_files USING btree (created_at, scope, workflow_run_id, id);


--
-- Name: idx_workflow_files_library; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_files_library ON public.workflow_files USING btree (scope, org_id, path, is_current, archived);


--
-- Name: idx_workflow_files_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_files_run ON public.workflow_files USING btree (workflow_run_id, id);


--
-- Name: idx_workflow_journal_entries_continuation; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_journal_entries_continuation ON public.workflow_journal_entries USING btree (continuation_id);


--
-- Name: idx_workflow_journal_entries_effect; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_journal_entries_effect ON public.workflow_journal_entries USING btree (effect_id);


--
-- Name: idx_workflow_journal_entries_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_journal_entries_run ON public.workflow_journal_entries USING btree (workflow_run_id, sequence);


--
-- Name: idx_workflow_mutexes_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_mutexes_archive ON public.workflow_mutexes USING btree (holder_run_id, updated_at, name);


--
-- Name: idx_workflow_mutexes_holder; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_mutexes_holder ON public.workflow_mutexes USING btree (holder_run_id);


--
-- Name: idx_workflow_revisions_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_revisions_archive ON public.workflow_revisions USING btree (created_at, workflow_id);


--
-- Name: idx_workflow_revisions_created; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_revisions_created ON public.workflow_revisions USING btree (workflow_id, created_at);


--
-- Name: idx_workflow_revisions_seq; Type: INDEX; Schema: public; Owner: -
--

CREATE UNIQUE INDEX idx_workflow_revisions_seq ON public.workflow_revisions USING btree (workflow_id, revision);


--
-- Name: idx_workflow_run_cursors_node; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_run_cursors_node ON public.workflow_run_cursors USING btree (workflow_run_id, node_id);


--
-- Name: idx_workflow_run_pending_interrupts_target; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_run_pending_interrupts_target ON public.workflow_run_pending_interrupts USING btree (workflow_run_id, cursor_id, requested_at);


--
-- Name: idx_workflow_runs_correlation; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_runs_correlation ON public.workflow_runs USING btree (workflow_id, correlation_key);


--
-- Name: idx_workflow_runs_pipeline_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_runs_pipeline_run ON public.workflow_runs USING btree (pipeline_run_id);


--
-- Name: idx_workflow_runs_scheduler_claim; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_runs_scheduler_claim ON public.workflow_runs USING btree (status, scheduler_claimed_until);


--
-- Name: idx_workflow_runs_status; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_runs_status ON public.workflow_runs USING btree (status);


--
-- Name: idx_workflow_runs_trigger_actor; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_runs_trigger_actor ON public.workflow_runs USING btree (trigger_actor_replica_id);


--
-- Name: idx_workflow_timer_interrupts_due; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_timer_interrupts_due ON public.workflow_timer_interrupts USING btree (next_due_at, workflow_run_id, timer_id);


--
-- Name: idx_workflow_trigger_firings_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_trigger_firings_archive ON public.workflow_trigger_firings USING btree (created_at, id);


--
-- Name: idx_workflow_trigger_firings_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_trigger_firings_run ON public.workflow_trigger_firings USING btree (workflow_run_id);


--
-- Name: idx_workflow_trigger_firings_trigger; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_trigger_firings_trigger ON public.workflow_trigger_firings USING btree (trigger_id);


--
-- Name: idx_workflow_triggers_due; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_triggers_due ON public.workflow_triggers USING btree (enabled, kind, next_execution);


--
-- Name: idx_workflow_triggers_workflow; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflow_triggers_workflow ON public.workflow_triggers USING btree (workflow_id);


--
-- Name: idx_workflows_name; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflows_name ON public.workflows USING btree (name);


--
-- Name: idx_workflows_org; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflows_org ON public.workflows USING btree (org_id);


--
-- Name: idx_workflows_resource_key; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workflows_resource_key ON public.workflows USING btree (resource_key);


--
-- Name: idx_workspace_abandonment_delivery; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_abandonment_delivery ON public.workspace_leases USING btree (status, abandonment_notified_at, updated_at);


--
-- Name: idx_workspace_checkouts_lease; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_checkouts_lease ON public.workspace_checkouts USING btree (workspace_id, leased_until);


--
-- Name: idx_workspace_downloads_expiry; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_downloads_expiry ON public.workspace_downloads USING btree (workspace_id, version, expires_at);


--
-- Name: idx_workspace_leases_archive; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_leases_archive ON public.workspace_leases USING btree (status, created_at, admission_id, id);


--
-- Name: idx_workspace_leases_expiry; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_leases_expiry ON public.workspace_leases USING btree (status, leased_until);


--
-- Name: idx_workspace_leases_worker; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_leases_worker ON public.workspace_leases USING btree (worker_instance_id, status);


--
-- Name: idx_workspace_objects_pack; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_objects_pack ON public.workspace_objects USING btree (workspace_id, pack_id);


--
-- Name: idx_workspace_readers_lease; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_readers_lease ON public.workspace_readers USING btree (workspace_id, lease_until);


--
-- Name: idx_workspace_receipts_checkout; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_receipts_checkout ON public.workspace_receipts USING btree (checkout_id, consumed);


--
-- Name: idx_workspace_receipts_workspace; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_receipts_workspace ON public.workspace_receipts USING btree (workspace_id);


--
-- Name: idx_workspace_snapshot_run; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_snapshot_run ON public.workspace_snapshots USING btree (workspace_id, workflow_run_id, version);


--
-- Name: idx_workspace_snapshot_uri; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_snapshot_uri ON public.workspace_snapshots USING btree (revision_id);


--
-- Name: idx_workspace_transfers_pending; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_transfers_pending ON public.workspace_transfers USING btree (state, lease_until);


--
-- Name: idx_workspace_transfers_roots; Type: INDEX; Schema: public; Owner: -
--

CREATE INDEX idx_workspace_transfers_roots ON public.workspace_transfers USING btree (workspace_id, version, expires_at);


--
-- Name: agent_directives agent_directives_replica_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.agent_directives
    ADD CONSTRAINT agent_directives_replica_id_fkey FOREIGN KEY (replica_id) REFERENCES public.replicas(replica_id) ON DELETE CASCADE;


--
-- Name: calendar_subscriptions calendar_subscriptions_principal_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.calendar_subscriptions
    ADD CONSTRAINT calendar_subscriptions_principal_id_fkey FOREIGN KEY (principal_id) REFERENCES public.users(id) ON DELETE CASCADE;


--
-- Name: console_bindings console_bindings_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.console_bindings
    ADD CONSTRAINT console_bindings_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.console_sessions(id) ON DELETE CASCADE;


--
-- Name: console_cells console_cells_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.console_cells
    ADD CONSTRAINT console_cells_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.console_sessions(id) ON DELETE CASCADE;


--
-- Name: console_functions console_functions_cell_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.console_functions
    ADD CONSTRAINT console_functions_cell_id_fkey FOREIGN KEY (cell_id) REFERENCES public.console_cells(id) ON DELETE CASCADE;


--
-- Name: console_functions console_functions_session_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.console_functions
    ADD CONSTRAINT console_functions_session_id_fkey FOREIGN KEY (session_id) REFERENCES public.console_sessions(id) ON DELETE CASCADE;


--
-- Name: execution_profile_agent_statuses execution_profile_agent_statuses_profile_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.execution_profile_agent_statuses
    ADD CONSTRAINT execution_profile_agent_statuses_profile_id_fkey FOREIGN KEY (profile_id) REFERENCES public.execution_profiles(id) ON DELETE CASCADE;


--
-- Name: execution_profile_operations execution_profile_operations_profile_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.execution_profile_operations
    ADD CONSTRAINT execution_profile_operations_profile_id_fkey FOREIGN KEY (profile_id) REFERENCES public.execution_profiles(id) ON DELETE CASCADE;


--
-- Name: execution_profile_revisions execution_profile_revisions_profile_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.execution_profile_revisions
    ADD CONSTRAINT execution_profile_revisions_profile_id_fkey FOREIGN KEY (profile_id) REFERENCES public.execution_profiles(id) ON DELETE CASCADE;


--
-- Name: external_operations external_operations_binding_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.external_operations
    ADD CONSTRAINT external_operations_binding_id_fkey FOREIGN KEY (binding_id) REFERENCES public.orchestration_bindings(id) ON DELETE CASCADE;


--
-- Name: freeze_windows freeze_windows_workflow_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.freeze_windows
    ADD CONSTRAINT freeze_windows_workflow_id_fkey FOREIGN KEY (workflow_id) REFERENCES public.workflows(id) ON DELETE CASCADE;


--
-- Name: function_adapter_workflows function_adapter_workflows_export_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_adapter_workflows
    ADD CONSTRAINT function_adapter_workflows_export_id_fkey FOREIGN KEY (export_id) REFERENCES public.function_exports(id) ON DELETE CASCADE;


--
-- Name: function_adapter_workflows function_adapter_workflows_workflow_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_adapter_workflows
    ADD CONSTRAINT function_adapter_workflows_workflow_id_fkey FOREIGN KEY (workflow_id) REFERENCES public.workflows(id) ON DELETE CASCADE;


--
-- Name: function_aliases function_aliases_package_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_aliases
    ADD CONSTRAINT function_aliases_package_id_fkey FOREIGN KEY (package_id) REFERENCES public.function_packages(id) ON DELETE CASCADE;


--
-- Name: function_aliases function_aliases_version_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_aliases
    ADD CONSTRAINT function_aliases_version_id_fkey FOREIGN KEY (version_id) REFERENCES public.function_versions(id);


--
-- Name: function_exports function_exports_version_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_exports
    ADD CONSTRAINT function_exports_version_id_fkey FOREIGN KEY (version_id) REFERENCES public.function_versions(id) ON DELETE CASCADE;


--
-- Name: function_versions function_versions_artifact_digest_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_versions
    ADD CONSTRAINT function_versions_artifact_digest_fkey FOREIGN KEY (artifact_digest) REFERENCES public.function_artifacts(digest);


--
-- Name: function_versions function_versions_package_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.function_versions
    ADD CONSTRAINT function_versions_package_id_fkey FOREIGN KEY (package_id) REFERENCES public.function_packages(id) ON DELETE CASCADE;


--
-- Name: ingress_admissions ingress_admissions_pipeline_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ingress_admissions
    ADD CONSTRAINT ingress_admissions_pipeline_id_fkey FOREIGN KEY (pipeline_id) REFERENCES public.pipelines(id) ON DELETE CASCADE;


--
-- Name: ingress_admissions ingress_admissions_workflow_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ingress_admissions
    ADD CONSTRAINT ingress_admissions_workflow_id_fkey FOREIGN KEY (workflow_id) REFERENCES public.workflows(id) ON DELETE CASCADE;


--
-- Name: ingress_events ingress_events_admission_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.ingress_events
    ADD CONSTRAINT ingress_events_admission_id_fkey FOREIGN KEY (admission_id) REFERENCES public.ingress_admissions(id) ON DELETE CASCADE;


--
-- Name: notification_conversations notification_conversations_delivery_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_conversations
    ADD CONSTRAINT notification_conversations_delivery_id_fkey FOREIGN KEY (delivery_id) REFERENCES public.notification_deliveries(id) ON DELETE CASCADE;


--
-- Name: notification_conversations notification_conversations_interaction_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_conversations
    ADD CONSTRAINT notification_conversations_interaction_id_fkey FOREIGN KEY (interaction_id) REFERENCES public.notification_interactions(id) ON DELETE CASCADE;


--
-- Name: notification_deliveries notification_deliveries_notification_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_deliveries
    ADD CONSTRAINT notification_deliveries_notification_id_fkey FOREIGN KEY (notification_id) REFERENCES public.notifications(id) ON DELETE CASCADE;


--
-- Name: notification_interactions notification_interactions_notification_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_interactions
    ADD CONSTRAINT notification_interactions_notification_id_fkey FOREIGN KEY (notification_id) REFERENCES public.notifications(id) ON DELETE CASCADE;


--
-- Name: notification_interactions notification_interactions_resolved_by_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_interactions
    ADD CONSTRAINT notification_interactions_resolved_by_fkey FOREIGN KEY (resolved_by) REFERENCES public.users(id) ON DELETE SET NULL;


--
-- Name: notification_policies notification_policies_workflow_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_policies
    ADD CONSTRAINT notification_policies_workflow_id_fkey FOREIGN KEY (workflow_id) REFERENCES public.workflows(id) ON DELETE CASCADE;


--
-- Name: notification_receipts notification_receipts_notification_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.notification_receipts
    ADD CONSTRAINT notification_receipts_notification_id_fkey FOREIGN KEY (notification_id) REFERENCES public.notifications(id) ON DELETE CASCADE;


--
-- Name: orchestration_adapter_poll_dispatches orchestration_adapter_poll_dispatches_adapter_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_adapter_poll_dispatches
    ADD CONSTRAINT orchestration_adapter_poll_dispatches_adapter_id_fkey FOREIGN KEY (adapter_id) REFERENCES public.orchestration_adapters(id) ON DELETE CASCADE;


--
-- Name: orchestration_adapter_polls orchestration_adapter_polls_adapter_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_adapter_polls
    ADD CONSTRAINT orchestration_adapter_polls_adapter_id_fkey FOREIGN KEY (adapter_id) REFERENCES public.orchestration_adapters(id) ON DELETE CASCADE;


--
-- Name: orchestration_adapter_revisions orchestration_adapter_revisions_adapter_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_adapter_revisions
    ADD CONSTRAINT orchestration_adapter_revisions_adapter_id_fkey FOREIGN KEY (adapter_id) REFERENCES public.orchestration_adapters(id) ON DELETE CASCADE;


--
-- Name: orchestration_bindings orchestration_bindings_adapter_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_bindings
    ADD CONSTRAINT orchestration_bindings_adapter_id_fkey FOREIGN KEY (adapter_id) REFERENCES public.orchestration_adapters(id);


--
-- Name: orchestration_bindings orchestration_bindings_admission_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_bindings
    ADD CONSTRAINT orchestration_bindings_admission_id_fkey FOREIGN KEY (admission_id) REFERENCES public.ingress_admissions(id) ON DELETE CASCADE;


--
-- Name: orchestration_commands orchestration_commands_binding_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_commands
    ADD CONSTRAINT orchestration_commands_binding_id_fkey FOREIGN KEY (binding_id) REFERENCES public.orchestration_bindings(id) ON DELETE CASCADE;


--
-- Name: orchestration_correlation_aliases orchestration_correlation_aliases_binding_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_correlation_aliases
    ADD CONSTRAINT orchestration_correlation_aliases_binding_id_fkey FOREIGN KEY (binding_id) REFERENCES public.orchestration_bindings(id) ON DELETE CASCADE;


--
-- Name: orchestration_epochs orchestration_epochs_binding_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_epochs
    ADD CONSTRAINT orchestration_epochs_binding_id_fkey FOREIGN KEY (binding_id) REFERENCES public.orchestration_bindings(id) ON DELETE CASCADE;


--
-- Name: orchestration_epochs orchestration_epochs_pipeline_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_epochs
    ADD CONSTRAINT orchestration_epochs_pipeline_run_id_fkey FOREIGN KEY (pipeline_run_id) REFERENCES public.pipeline_runs(id);


--
-- Name: orchestration_event_reductions orchestration_event_reductions_binding_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_event_reductions
    ADD CONSTRAINT orchestration_event_reductions_binding_id_fkey FOREIGN KEY (binding_id) REFERENCES public.orchestration_bindings(id) ON DELETE CASCADE;


--
-- Name: orchestration_event_reductions orchestration_event_reductions_inbox_event_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_event_reductions
    ADD CONSTRAINT orchestration_event_reductions_inbox_event_id_fkey FOREIGN KEY (inbox_event_id) REFERENCES public.ingress_events(id) ON DELETE CASCADE;


--
-- Name: orchestration_evidence orchestration_evidence_binding_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_evidence
    ADD CONSTRAINT orchestration_evidence_binding_id_fkey FOREIGN KEY (binding_id) REFERENCES public.orchestration_bindings(id) ON DELETE CASCADE;


--
-- Name: orchestration_evidence orchestration_evidence_source_event_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_evidence
    ADD CONSTRAINT orchestration_evidence_source_event_id_fkey FOREIGN KEY (source_event_id) REFERENCES public.ingress_events(id) ON DELETE SET NULL;


--
-- Name: orchestration_pending_intents orchestration_pending_intents_binding_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.orchestration_pending_intents
    ADD CONSTRAINT orchestration_pending_intents_binding_id_fkey FOREIGN KEY (binding_id) REFERENCES public.orchestration_bindings(id) ON DELETE CASCADE;


--
-- Name: pipeline_member_attempts pipeline_member_attempts_pipeline_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_member_attempts
    ADD CONSTRAINT pipeline_member_attempts_pipeline_run_id_fkey FOREIGN KEY (pipeline_run_id) REFERENCES public.pipeline_runs(id) ON DELETE CASCADE;


--
-- Name: pipeline_member_attempts pipeline_member_attempts_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_member_attempts
    ADD CONSTRAINT pipeline_member_attempts_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id);


--
-- Name: pipeline_revisions pipeline_revisions_pipeline_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_revisions
    ADD CONSTRAINT pipeline_revisions_pipeline_id_fkey FOREIGN KEY (pipeline_id) REFERENCES public.pipelines(id) ON DELETE CASCADE;


--
-- Name: pipeline_runs pipeline_runs_pipeline_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_runs
    ADD CONSTRAINT pipeline_runs_pipeline_id_fkey FOREIGN KEY (pipeline_id) REFERENCES public.pipelines(id);


--
-- Name: pipeline_trigger_firings pipeline_trigger_firings_pipeline_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_trigger_firings
    ADD CONSTRAINT pipeline_trigger_firings_pipeline_run_id_fkey FOREIGN KEY (pipeline_run_id) REFERENCES public.pipeline_runs(id);


--
-- Name: pipeline_trigger_firings pipeline_trigger_firings_trigger_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_trigger_firings
    ADD CONSTRAINT pipeline_trigger_firings_trigger_id_fkey FOREIGN KEY (trigger_id) REFERENCES public.pipeline_triggers(id) ON DELETE CASCADE;


--
-- Name: pipeline_triggers pipeline_triggers_pipeline_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.pipeline_triggers
    ADD CONSTRAINT pipeline_triggers_pipeline_id_fkey FOREIGN KEY (pipeline_id) REFERENCES public.pipelines(id) ON DELETE CASCADE;


--
-- Name: replica_provider_registrations replica_provider_registrations_replica_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.replica_provider_registrations
    ADD CONSTRAINT replica_provider_registrations_replica_id_fkey FOREIGN KEY (replica_id) REFERENCES public.replicas(replica_id) ON DELETE CASCADE;


--
-- Name: replica_samples replica_samples_replica_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.replica_samples
    ADD CONSTRAINT replica_samples_replica_id_fkey FOREIGN KEY (replica_id) REFERENCES public.replicas(replica_id) ON DELETE CASCADE;


--
-- Name: workflow_ai_usage workflow_ai_usage_effect_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_ai_usage
    ADD CONSTRAINT workflow_ai_usage_effect_id_fkey FOREIGN KEY (effect_id) REFERENCES public.workflow_effects(id) ON DELETE CASCADE;


--
-- Name: workflow_ai_usage workflow_ai_usage_workflow_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_ai_usage
    ADD CONSTRAINT workflow_ai_usage_workflow_id_fkey FOREIGN KEY (workflow_id) REFERENCES public.workflows(id) ON DELETE CASCADE;


--
-- Name: workflow_ai_usage workflow_ai_usage_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_ai_usage
    ADD CONSTRAINT workflow_ai_usage_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id) ON DELETE CASCADE;


--
-- Name: workflow_continuations workflow_continuations_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_continuations
    ADD CONSTRAINT workflow_continuations_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id) ON DELETE CASCADE;


--
-- Name: workflow_cursor_frames workflow_cursor_frames_workflow_run_id_cursor_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_cursor_frames
    ADD CONSTRAINT workflow_cursor_frames_workflow_run_id_cursor_id_fkey FOREIGN KEY (workflow_run_id, cursor_id) REFERENCES public.workflow_run_cursors(workflow_run_id, cursor_id) ON DELETE CASCADE;


--
-- Name: workflow_effect_dispatches workflow_effect_dispatches_effect_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_effect_dispatches
    ADD CONSTRAINT workflow_effect_dispatches_effect_id_fkey FOREIGN KEY (effect_id) REFERENCES public.workflow_effects(id) ON DELETE CASCADE;


--
-- Name: workflow_effect_output_events workflow_effect_output_events_effect_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_effect_output_events
    ADD CONSTRAINT workflow_effect_output_events_effect_id_fkey FOREIGN KEY (effect_id) REFERENCES public.workflow_effects(id) ON DELETE CASCADE;


--
-- Name: workflow_effects workflow_effects_continuation_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_effects
    ADD CONSTRAINT workflow_effects_continuation_id_fkey FOREIGN KEY (continuation_id) REFERENCES public.workflow_continuations(id) ON DELETE CASCADE;


--
-- Name: workflow_files workflow_files_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_files
    ADD CONSTRAINT workflow_files_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id) ON DELETE CASCADE;


--
-- Name: workflow_journal_entries workflow_journal_entries_continuation_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_journal_entries
    ADD CONSTRAINT workflow_journal_entries_continuation_id_fkey FOREIGN KEY (continuation_id) REFERENCES public.workflow_continuations(id) ON DELETE SET NULL;


--
-- Name: workflow_journal_entries workflow_journal_entries_effect_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_journal_entries
    ADD CONSTRAINT workflow_journal_entries_effect_id_fkey FOREIGN KEY (effect_id) REFERENCES public.workflow_effects(id) ON DELETE SET NULL;


--
-- Name: workflow_journal_entries workflow_journal_entries_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_journal_entries
    ADD CONSTRAINT workflow_journal_entries_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id) ON DELETE CASCADE;


--
-- Name: workflow_mutexes workflow_mutexes_holder_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_mutexes
    ADD CONSTRAINT workflow_mutexes_holder_run_id_fkey FOREIGN KEY (holder_run_id) REFERENCES public.workflow_runs(id) ON DELETE SET NULL;


--
-- Name: workflow_revisions workflow_revisions_workflow_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_revisions
    ADD CONSTRAINT workflow_revisions_workflow_id_fkey FOREIGN KEY (workflow_id) REFERENCES public.workflows(id) ON DELETE CASCADE;


--
-- Name: workflow_run_cursors workflow_run_cursors_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_run_cursors
    ADD CONSTRAINT workflow_run_cursors_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id) ON DELETE CASCADE;


--
-- Name: workflow_run_event_sources workflow_run_event_sources_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_run_event_sources
    ADD CONSTRAINT workflow_run_event_sources_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id) ON DELETE CASCADE;


--
-- Name: workflow_run_frames workflow_run_frames_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_run_frames
    ADD CONSTRAINT workflow_run_frames_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id) ON DELETE CASCADE;


--
-- Name: workflow_run_pending_interrupts workflow_run_pending_interrupts_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_run_pending_interrupts
    ADD CONSTRAINT workflow_run_pending_interrupts_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id) ON DELETE CASCADE;


--
-- Name: workflow_runs workflow_runs_pipeline_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_runs
    ADD CONSTRAINT workflow_runs_pipeline_run_id_fkey FOREIGN KEY (pipeline_run_id) REFERENCES public.pipeline_runs(id);


--
-- Name: workflow_runs workflow_runs_trigger_actor_replica_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_runs
    ADD CONSTRAINT workflow_runs_trigger_actor_replica_id_fkey FOREIGN KEY (trigger_actor_replica_id) REFERENCES public.replicas(replica_id);


--
-- Name: workflow_runs workflow_runs_workflow_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_runs
    ADD CONSTRAINT workflow_runs_workflow_id_fkey FOREIGN KEY (workflow_id) REFERENCES public.workflows(id);


--
-- Name: workflow_timer_interrupts workflow_timer_interrupts_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_timer_interrupts
    ADD CONSTRAINT workflow_timer_interrupts_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id) ON DELETE CASCADE;


--
-- Name: workflow_trigger_firings workflow_trigger_firings_trigger_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_trigger_firings
    ADD CONSTRAINT workflow_trigger_firings_trigger_id_fkey FOREIGN KEY (trigger_id) REFERENCES public.workflow_triggers(id) ON DELETE CASCADE;


--
-- Name: workflow_trigger_firings workflow_trigger_firings_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_trigger_firings
    ADD CONSTRAINT workflow_trigger_firings_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id);


--
-- Name: workflow_triggers workflow_triggers_workflow_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_triggers
    ADD CONSTRAINT workflow_triggers_workflow_id_fkey FOREIGN KEY (workflow_id) REFERENCES public.workflows(id) ON DELETE CASCADE;


--
-- Name: workflow_vm_modules workflow_vm_modules_workflow_run_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workflow_vm_modules
    ADD CONSTRAINT workflow_vm_modules_workflow_run_id_fkey FOREIGN KEY (workflow_run_id) REFERENCES public.workflow_runs(id) ON DELETE CASCADE;


--
-- Name: workspace_checkouts workspace_checkouts_workspace_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_checkouts
    ADD CONSTRAINT workspace_checkouts_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES public.durable_workspaces(id);


--
-- Name: workspace_downloads workspace_downloads_workspace_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_downloads
    ADD CONSTRAINT workspace_downloads_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES public.durable_workspaces(id);


--
-- Name: workspace_gc_state workspace_gc_state_workspace_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_gc_state
    ADD CONSTRAINT workspace_gc_state_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES public.durable_workspaces(id);


--
-- Name: workspace_leases workspace_leases_admission_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_leases
    ADD CONSTRAINT workspace_leases_admission_id_fkey FOREIGN KEY (admission_id) REFERENCES public.ingress_admissions(id) ON DELETE CASCADE;


--
-- Name: workspace_objects workspace_objects_workspace_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_objects
    ADD CONSTRAINT workspace_objects_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES public.durable_workspaces(id);


--
-- Name: workspace_readers workspace_readers_workspace_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_readers
    ADD CONSTRAINT workspace_readers_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES public.durable_workspaces(id);


--
-- Name: workspace_receipts workspace_receipts_workspace_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_receipts
    ADD CONSTRAINT workspace_receipts_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES public.durable_workspaces(id);


--
-- Name: workspace_snapshots workspace_snapshots_workspace_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_snapshots
    ADD CONSTRAINT workspace_snapshots_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES public.durable_workspaces(id);


--
-- Name: workspace_transfers workspace_transfers_workspace_id_fkey; Type: FK CONSTRAINT; Schema: public; Owner: -
--

ALTER TABLE ONLY public.workspace_transfers
    ADD CONSTRAINT workspace_transfers_workspace_id_fkey FOREIGN KEY (workspace_id) REFERENCES public.durable_workspaces(id);


--
-- PostgreSQL database dump complete
--
