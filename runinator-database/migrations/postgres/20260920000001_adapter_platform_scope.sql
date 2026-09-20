-- Adapters become platform-ownable so the personal operating profile, which has no organizations,
-- can still poll and receive webhooks. Alias uniqueness splits into an organization-scoped and a
-- platform-scoped index, the same shape settings and execution profiles already use.
ALTER TABLE orchestration_adapters ALTER COLUMN org_id DROP NOT NULL;
ALTER TABLE orchestration_adapters
    DROP CONSTRAINT IF EXISTS orchestration_adapters_org_id_name_key;

CREATE UNIQUE INDEX idx_orchestration_adapter_org_name
    ON orchestration_adapters(org_id, name) WHERE org_id IS NOT NULL;
CREATE UNIQUE INDEX idx_orchestration_adapter_platform_name
    ON orchestration_adapters(name) WHERE org_id IS NULL;
