-- Adapters become platform-ownable so the personal operating profile, which has no organizations,
-- can still poll and receive webhooks. MariaDB has no partial index, so platform ownership gets a
-- generated discriminator whose NULLs keep organization-scoped rows out of the platform index,
-- exactly as settings and execution profiles already do.
ALTER TABLE orchestration_adapters
    MODIFY COLUMN org_id BINARY(16) NULL,
    DROP INDEX idx_orchestration_adapter_name,
    ADD COLUMN platform_owner TINYINT
        AS (CASE WHEN org_id IS NULL THEN 1 ELSE NULL END) STORED,
    ADD UNIQUE INDEX idx_orchestration_adapter_org_name (org_id, name),
    ADD UNIQUE INDEX idx_orchestration_adapter_platform_name (platform_owner, name);
