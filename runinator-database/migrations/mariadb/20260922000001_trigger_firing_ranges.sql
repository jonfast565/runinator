ALTER TABLE workflow_trigger_firings ADD COLUMN first_slot TEXT NULL, ADD COLUMN last_slot TEXT NULL, ADD COLUMN slot_count BIGINT NOT NULL DEFAULT 1, ADD COLUMN reason TEXT NULL;
ALTER TABLE pipeline_trigger_firings ADD COLUMN first_slot TEXT NULL, ADD COLUMN last_slot TEXT NULL, ADD COLUMN slot_count BIGINT NOT NULL DEFAULT 1, ADD COLUMN reason TEXT NULL;
CREATE INDEX idx_workflow_trigger_firings_page ON workflow_trigger_firings(trigger_id, created_at, id);
CREATE INDEX idx_pipeline_trigger_firings_page ON pipeline_trigger_firings(trigger_id, created_at, id);
CREATE INDEX idx_workflow_runs_page ON workflow_runs(created_at, id);
CREATE INDEX idx_workflow_runs_status_page ON workflow_runs(status, created_at, id);
CREATE INDEX idx_pipeline_runs_page ON pipeline_runs(created_at, id);
CREATE INDEX idx_pipeline_runs_status_page ON pipeline_runs(status, created_at, id);
