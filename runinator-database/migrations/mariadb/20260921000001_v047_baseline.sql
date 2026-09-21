/*M!999999\- enable the sandbox mode */ 

/*!40101 SET @OLD_CHARACTER_SET_CLIENT=@@CHARACTER_SET_CLIENT */;
/*!40101 SET @OLD_CHARACTER_SET_RESULTS=@@CHARACTER_SET_RESULTS */;
/*!40101 SET @OLD_COLLATION_CONNECTION=@@COLLATION_CONNECTION */;
/*!40101 SET NAMES utf8mb4 */;
/*!40103 SET @OLD_TIME_ZONE=@@TIME_ZONE */;
/*!40103 SET TIME_ZONE='+00:00' */;
/*!40014 SET @OLD_UNIQUE_CHECKS=@@UNIQUE_CHECKS, UNIQUE_CHECKS=0 */;
/*!40014 SET @OLD_FOREIGN_KEY_CHECKS=@@FOREIGN_KEY_CHECKS, FOREIGN_KEY_CHECKS=0 */;
/*!40101 SET @OLD_SQL_MODE=@@SQL_MODE, SQL_MODE='NO_AUTO_VALUE_ON_ZERO' */;
/*M!100616 SET @OLD_NOTE_VERBOSITY=@@NOTE_VERBOSITY, NOTE_VERBOSITY=0 */;
DROP TABLE IF EXISTS `adapter_deliveries`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `adapter_deliveries` (
  `id` binary(16) NOT NULL,
  `adapter_id` binary(16) NOT NULL,
  `delivery_key` varchar(544) NOT NULL,
  `data` longtext NOT NULL,
  `state` varchar(32) NOT NULL,
  `received_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `claim_token` binary(16) DEFAULT NULL,
  `claimed_until` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `adapter_id` (`adapter_id`,`delivery_key`),
  KEY `idx_adapter_deliveries_state` (`state`,`received_at`),
  KEY `idx_adapter_deliveries_adapter_received` (`adapter_id`,`received_at`,`id`),
  KEY `idx_adapter_deliveries_adapter_state_received` (`adapter_id`,`state`,`received_at`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `adapter_inspection`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `adapter_inspection` (
  `adapter_id` binary(16) NOT NULL,
  `mode` varchar(32) NOT NULL,
  PRIMARY KEY (`adapter_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `agent_directives`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `agent_directives` (
  `directive_id` binary(16) NOT NULL,
  `replica_id` binary(16) NOT NULL,
  `kind_json` text NOT NULL,
  `state` varchar(16) NOT NULL DEFAULT 'pending',
  `issued_at` bigint(20) NOT NULL,
  `expires_at` bigint(20) NOT NULL,
  `published_at` bigint(20) DEFAULT NULL,
  `completed_at` bigint(20) DEFAULT NULL,
  `payload_json` text NOT NULL,
  `message` text DEFAULT NULL,
  `attempts` bigint(20) NOT NULL DEFAULT 0,
  `claimed_at` bigint(20) DEFAULT NULL,
  `claimed_by_runtime_id` varchar(255) DEFAULT NULL,
  PRIMARY KEY (`directive_id`),
  KEY `idx_agent_directives_due` (`state`,`expires_at`,`claimed_at`),
  KEY `idx_agent_directives_replica` (`replica_id`,`issued_at`),
  KEY `idx_agent_directives_archive` (`state`,`completed_at`,`issued_at`),
  CONSTRAINT `fk_agent_directives_replica` FOREIGN KEY (`replica_id`) REFERENCES `replicas` (`replica_id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `agent_enrollment_tokens`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `agent_enrollment_tokens` (
  `token_id` varchar(64) NOT NULL,
  `sealed_secret` longblob NOT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `labels_json` text NOT NULL,
  `service_url` text NOT NULL,
  `spki_pin` text DEFAULT NULL,
  `expires_at` bigint(20) NOT NULL,
  `consumed_at` bigint(20) DEFAULT NULL,
  `issued_by` binary(16) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `permanent` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`token_id`),
  KEY `idx_agent_enrollment_tokens_expiry` (`expires_at`,`consumed_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `api_keys`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `api_keys` (
  `id` binary(16) NOT NULL,
  `name` text NOT NULL,
  `principal_kind` varchar(32) NOT NULL,
  `principal_id` binary(16) NOT NULL,
  `system_role` varchar(32) DEFAULT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `action_ceiling_json` text DEFAULT NULL,
  `key_prefix` varchar(64) NOT NULL,
  `key_hash` text NOT NULL,
  `last_used_at` bigint(20) DEFAULT NULL,
  `expires_at` bigint(20) DEFAULT NULL,
  `disabled` tinyint(1) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `key_prefix` (`key_prefix`),
  KEY `idx_api_keys_principal` (`principal_kind`,`principal_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `archive_marks`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `archive_marks` (
  `id` binary(16) NOT NULL,
  `table_name` text NOT NULL,
  `primary_key` varchar(255) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `eligible_before` bigint(20) NOT NULL,
  `archive_day` text NOT NULL,
  `status` text NOT NULL DEFAULT 'marked',
  `claimed_by` varchar(255) DEFAULT NULL,
  `claimed_until` bigint(20) DEFAULT NULL,
  `attempts` bigint(20) NOT NULL DEFAULT 0,
  `last_error` text DEFAULT NULL,
  `marked_at` bigint(20) NOT NULL,
  `archived_at` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `table_name` (`table_name`(191),`primary_key`),
  KEY `idx_archive_marks_claim` (`status`(32),`archive_day`(32),`claimed_until`),
  KEY `idx_archive_marks_table_status` (`table_name`(191),`status`(32)),
  KEY `idx_archive_marks_completed` (`status`(32),`archived_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `audit_log`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `audit_log` (
  `id` binary(16) NOT NULL,
  `actor_id` binary(16) DEFAULT NULL,
  `actor_kind` varchar(32) NOT NULL DEFAULT 'unknown',
  `action` varchar(128) NOT NULL,
  `resource_type` varchar(64) DEFAULT NULL,
  `resource_id` binary(16) DEFAULT NULL,
  `outcome` varchar(32) NOT NULL DEFAULT 'success',
  `detail` text DEFAULT NULL,
  `metadata` text NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_audit_log_actor` (`actor_id`),
  KEY `idx_audit_log_action` (`action`),
  KEY `idx_audit_log_created` (`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `auth_sessions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `auth_sessions` (
  `id` binary(16) NOT NULL,
  `user_id` binary(16) NOT NULL,
  `refresh_token_hash` varchar(128) NOT NULL,
  `expires_at` bigint(20) NOT NULL,
  `revoked` tinyint(1) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `refresh_count` bigint(20) NOT NULL DEFAULT 0,
  `last_seen_at` bigint(20) NOT NULL DEFAULT 0,
  `user_agent` text DEFAULT NULL,
  `ip_address` varchar(64) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `refresh_token_hash` (`refresh_token_hash`),
  KEY `idx_auth_sessions_user` (`user_id`),
  KEY `idx_auth_sessions_expiry` (`expires_at`,`revoked`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `automation_records`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `automation_records` (
  `id` binary(16) NOT NULL,
  `record_type` varchar(128) NOT NULL,
  `workflow_run_id` binary(16) DEFAULT NULL,
  `external_item_id` binary(16) DEFAULT NULL,
  `node_id` text DEFAULT NULL,
  `provider` text NOT NULL,
  `resource_type` text NOT NULL,
  `external_id` text NOT NULL,
  `status` varchar(64) NOT NULL,
  `title` text DEFAULT NULL,
  `url` text DEFAULT NULL,
  `body` text DEFAULT NULL,
  `path` text DEFAULT NULL,
  `prompt` text DEFAULT NULL,
  `approval_type` text DEFAULT NULL,
  `resolved_by` text DEFAULT NULL,
  `resolved_at` bigint(20) DEFAULT NULL,
  `metadata` longtext NOT NULL,
  `data` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_automation_records_type` (`record_type`),
  KEY `idx_automation_records_workflow_run` (`workflow_run_id`),
  KEY `idx_automation_records_external_item` (`external_item_id`),
  KEY `idx_automation_records_archive` (`created_at`,`resolved_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `broker_ingress_messages`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `broker_ingress_messages` (
  `id` binary(16) NOT NULL,
  `scope_key` varchar(64) NOT NULL,
  `scope_kind` varchar(32) NOT NULL,
  `scope_id` binary(16) DEFAULT NULL,
  `delivery_id` binary(16) NOT NULL,
  `dedupe_key` varchar(512) NOT NULL,
  `command_kind` varchar(64) NOT NULL,
  `command` longtext NOT NULL,
  `state` varchar(32) NOT NULL,
  `reviewed_by` binary(16) DEFAULT NULL,
  `last_error` text DEFAULT NULL,
  `received_at` bigint(20) NOT NULL,
  `resolved_at` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_broker_ingress_message_dedupe` (`scope_key`,`dedupe_key`),
  KEY `idx_broker_ingress_messages_queue` (`scope_key`,`state`,`received_at`,`id`),
  KEY `idx_broker_ingress_messages_resolved` (`resolved_at`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `broker_ingress_sessions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `broker_ingress_sessions` (
  `scope_key` varchar(64) NOT NULL,
  `scope_kind` varchar(32) NOT NULL,
  `scope_id` binary(16) DEFAULT NULL,
  `mode` varchar(64) NOT NULL,
  `updated_by` binary(16) DEFAULT NULL,
  `updated_at` bigint(20) NOT NULL,
  `expires_at` bigint(20) NOT NULL DEFAULT 0,
  PRIMARY KEY (`scope_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `broker_messages`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `broker_messages` (
  `id` binary(16) NOT NULL,
  `channel` varchar(32) NOT NULL,
  `direction` varchar(16) NOT NULL,
  `message_kind` varchar(64) NOT NULL,
  `workflow_run_id` binary(16) DEFAULT NULL,
  `delivery_id` binary(16) DEFAULT NULL,
  `dedupe_key` varchar(512) DEFAULT NULL,
  `trace_id` binary(16) DEFAULT NULL,
  `payload` longtext NOT NULL,
  `occurred_at` bigint(20) NOT NULL,
  `adapter_id` binary(16) DEFAULT NULL,
  `poll_attempt_id` binary(16) DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_broker_messages_workflow` (`workflow_run_id`,`occurred_at`,`id`),
  KEY `idx_broker_messages_channel` (`channel`,`occurred_at`,`id`),
  KEY `idx_broker_messages_retention` (`occurred_at`,`id`),
  KEY `idx_broker_messages_adapter` (`adapter_id`,`occurred_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `calendar_subscriptions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `calendar_subscriptions` (
  `id` binary(16) NOT NULL,
  `principal_id` binary(16) NOT NULL,
  `scope_kind` varchar(32) NOT NULL,
  `scope_id` binary(16) DEFAULT NULL,
  `token_hash` varchar(64) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `token_hash` (`token_hash`),
  KEY `idx_calendar_subscriptions_principal` (`principal_id`),
  CONSTRAINT `fk_calendar_subscriptions_principal` FOREIGN KEY (`principal_id`) REFERENCES `users` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `catalog_items`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `catalog_items` (
  `id` binary(16) NOT NULL,
  `uri` varchar(512) NOT NULL,
  `item_type` varchar(128) NOT NULL,
  `name` text NOT NULL,
  `version` text NOT NULL,
  `document` longtext NOT NULL,
  `metadata` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uri` (`uri`),
  KEY `idx_catalog_items_type` (`item_type`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `console_bindings`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `console_bindings` (
  `id` binary(16) NOT NULL,
  `session_id` binary(16) NOT NULL,
  `name` varchar(255) NOT NULL,
  `cell_id` binary(16) DEFAULT NULL,
  `value` text NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_console_bindings_name` (`session_id`,`name`),
  KEY `idx_console_bindings_cell` (`cell_id`),
  CONSTRAINT `fk_console_bindings_session` FOREIGN KEY (`session_id`) REFERENCES `console_sessions` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `console_cells`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `console_cells` (
  `id` binary(16) NOT NULL,
  `session_id` binary(16) NOT NULL,
  `position` bigint(20) NOT NULL,
  `label` text DEFAULT NULL,
  `source` text NOT NULL,
  `kind` text DEFAULT NULL,
  `status` text NOT NULL,
  `result` text DEFAULT NULL,
  `error` text DEFAULT NULL,
  `workflow_run_id` binary(16) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_console_cells_session` (`session_id`,`position`),
  KEY `idx_console_cells_run` (`workflow_run_id`),
  CONSTRAINT `fk_console_cells_session` FOREIGN KEY (`session_id`) REFERENCES `console_sessions` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `console_functions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `console_functions` (
  `id` binary(16) NOT NULL,
  `session_id` binary(16) NOT NULL,
  `cell_id` binary(16) NOT NULL,
  `name` varchar(255) NOT NULL,
  `is_task` tinyint(1) NOT NULL,
  `source` text NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_console_functions_name` (`session_id`,`name`),
  KEY `idx_console_functions_cell` (`cell_id`),
  CONSTRAINT `fk_console_functions_cell` FOREIGN KEY (`cell_id`) REFERENCES `console_cells` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_console_functions_session` FOREIGN KEY (`session_id`) REFERENCES `console_sessions` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `console_sessions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `console_sessions` (
  `id` binary(16) NOT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `name` varchar(255) NOT NULL,
  `created_by` binary(16) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_console_sessions_org` (`org_id`),
  KEY `idx_console_sessions_created_by` (`created_by`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `dead_letters`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `dead_letters` (
  `id` binary(16) NOT NULL,
  `channel` varchar(64) NOT NULL,
  `event_id` binary(16) DEFAULT NULL,
  `dedupe_key` varchar(255) DEFAULT NULL,
  `attempts` bigint(20) NOT NULL DEFAULT 0,
  `error` text NOT NULL,
  `payload` text NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_dead_letters_channel` (`channel`),
  KEY `idx_dead_letters_created` (`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `durable_workspaces`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `durable_workspaces` (
  `id` binary(16) NOT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `updated_at` bigint(20) NOT NULL,
  `tenant_key` varchar(36) NOT NULL,
  `workspace_key` varchar(255) NOT NULL,
  `head_version` bigint(20) NOT NULL DEFAULT 0,
  `revision` bigint(20) NOT NULL DEFAULT 1,
  `deleted_at` bigint(20) DEFAULT NULL,
  `metadata_json` longtext NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `tenant_key` (`tenant_key`,`workspace_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `execution_profile_agent_statuses`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `execution_profile_agent_statuses` (
  `profile_id` binary(16) NOT NULL,
  `agent_id` binary(16) NOT NULL,
  `config_digest` varchar(64) NOT NULL,
  `approval` varchar(32) NOT NULL,
  `last_seen_at` bigint(20) NOT NULL,
  `last_attempt_at` bigint(20) DEFAULT NULL,
  `last_success_at` bigint(20) DEFAULT NULL,
  `last_error` text DEFAULT NULL,
  PRIMARY KEY (`profile_id`,`agent_id`,`config_digest`),
  KEY `idx_execution_profile_agent_statuses_current` (`profile_id`,`config_digest`,`last_seen_at`),
  CONSTRAINT `fk_execution_profile_agent_status_profile` FOREIGN KEY (`profile_id`) REFERENCES `execution_profiles` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `execution_profile_operations`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `execution_profile_operations` (
  `id` binary(16) NOT NULL,
  `profile_id` binary(16) NOT NULL,
  `config_digest` varchar(64) NOT NULL,
  `kind` varchar(32) NOT NULL,
  `state` varchar(32) NOT NULL,
  `active_key` bigint(20) DEFAULT NULL,
  `requested_at` bigint(20) NOT NULL,
  `requested_by` binary(16) DEFAULT NULL,
  `claimed_by` binary(16) DEFAULT NULL,
  `started_at` bigint(20) DEFAULT NULL,
  `lease_expires_at` bigint(20) DEFAULT NULL,
  `completed_at` bigint(20) DEFAULT NULL,
  `error` text DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_execution_profile_operations_one_active` (`profile_id`,`config_digest`,`active_key`),
  KEY `idx_execution_profile_operations_latest` (`profile_id`,`config_digest`,`requested_at`),
  KEY `idx_execution_profile_operations_pending` (`state`,`requested_at`),
  CONSTRAINT `fk_execution_profile_operation_profile` FOREIGN KEY (`profile_id`) REFERENCES `execution_profiles` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `execution_profile_revisions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `execution_profile_revisions` (
  `profile_id` binary(16) NOT NULL,
  `revision` bigint(20) NOT NULL,
  `digest` varchar(64) NOT NULL,
  `size_bytes` bigint(20) NOT NULL,
  `publisher_id` binary(16) DEFAULT NULL,
  `expires_at` bigint(20) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `uri` text NOT NULL,
  PRIMARY KEY (`profile_id`,`revision`),
  CONSTRAINT `fk_execution_profile_revision_profile` FOREIGN KEY (`profile_id`) REFERENCES `execution_profiles` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `execution_profiles`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `execution_profiles` (
  `id` binary(16) NOT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `name` varchar(255) NOT NULL,
  `description` text NOT NULL,
  `credential_scopes` text NOT NULL,
  `collection_json` longtext NOT NULL,
  `exposure_json` longtext NOT NULL,
  `config_version` bigint(20) NOT NULL,
  `config_digest` varchar(64) NOT NULL,
  `enabled` tinyint(1) NOT NULL,
  `current_revision` bigint(20) DEFAULT NULL,
  `current_digest` varchar(64) DEFAULT NULL,
  `current_publisher_id` binary(16) DEFAULT NULL,
  `published_at` bigint(20) DEFAULT NULL,
  `expires_at` bigint(20) DEFAULT NULL,
  `refresh_requested_at` bigint(20) DEFAULT NULL,
  `health` varchar(32) NOT NULL,
  `last_error` text DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `platform_owner` tinyint(4) GENERATED ALWAYS AS (case when `org_id` is null then 1 else NULL end) STORED,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_execution_profiles_org_name` (`org_id`,`name`),
  UNIQUE KEY `idx_execution_profiles_platform_name` (`platform_owner`,`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `external_operations`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `external_operations` (
  `id` binary(16) NOT NULL,
  `binding_id` binary(16) NOT NULL,
  `operation_key` varchar(512) NOT NULL,
  `provider` varchar(255) NOT NULL,
  `action` varchar(255) NOT NULL,
  `semantics` varchar(32) NOT NULL,
  `attempt` bigint(20) NOT NULL DEFAULT 0,
  `status` varchar(32) NOT NULL,
  `ambiguous` tinyint(1) NOT NULL DEFAULT 0,
  `provenance` longtext NOT NULL,
  `receipt` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `epoch` bigint(20) NOT NULL DEFAULT 0,
  `workflow_run_id` binary(16) DEFAULT NULL,
  `effect_id` binary(16) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_external_operation_key` (`binding_id`,`operation_key`),
  UNIQUE KEY `idx_external_operations_effect` (`effect_id`),
  KEY `idx_external_operations_status` (`binding_id`,`status`,`updated_at`),
  KEY `idx_external_operations_archive` (`status`,`created_at`,`binding_id`,`id`),
  CONSTRAINT `fk_external_operation_binding` FOREIGN KEY (`binding_id`) REFERENCES `orchestration_bindings` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `freeze_windows`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `freeze_windows` (
  `id` binary(16) NOT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `workflow_id` binary(16) DEFAULT NULL,
  `name` text NOT NULL,
  `reason` text DEFAULT NULL,
  `starts_at` bigint(20) NOT NULL,
  `ends_at` bigint(20) NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `schedule` longtext DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_freeze_windows_active` (`enabled`,`starts_at`,`ends_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `function_adapter_workflows`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `function_adapter_workflows` (
  `id` binary(16) NOT NULL,
  `export_id` binary(16) NOT NULL,
  `workflow_id` binary(16) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_function_adapter_export` (`export_id`),
  KEY `idx_function_adapter_workflow` (`workflow_id`),
  CONSTRAINT `fk_function_adapter_export` FOREIGN KEY (`export_id`) REFERENCES `function_exports` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `function_aliases`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `function_aliases` (
  `id` binary(16) NOT NULL,
  `package_id` binary(16) NOT NULL,
  `name` varchar(255) NOT NULL,
  `version_id` binary(16) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_function_aliases_name` (`package_id`,`name`),
  KEY `idx_function_aliases_version` (`version_id`),
  CONSTRAINT `fk_function_aliases_package` FOREIGN KEY (`package_id`) REFERENCES `function_packages` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_function_aliases_version` FOREIGN KEY (`version_id`) REFERENCES `function_versions` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `function_artifacts`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `function_artifacts` (
  `digest` varchar(128) NOT NULL,
  `size_bytes` bigint(20) NOT NULL,
  `uri` text NOT NULL,
  `media_type` varchar(128) NOT NULL DEFAULT 'application/zip',
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`digest`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `function_exports`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `function_exports` (
  `id` binary(16) NOT NULL,
  `version_id` binary(16) NOT NULL,
  `name` varchar(255) NOT NULL,
  `handler` varchar(512) NOT NULL,
  `description` text DEFAULT NULL,
  `input` longtext NOT NULL,
  `output` longtext NOT NULL,
  `limits` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_function_exports_name` (`version_id`,`name`),
  CONSTRAINT `fk_function_exports_version` FOREIGN KEY (`version_id`) REFERENCES `function_versions` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `function_packages`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `function_packages` (
  `id` binary(16) NOT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `namespace` varchar(255) DEFAULT NULL,
  `name` varchar(255) NOT NULL,
  `identity_key` varchar(512) NOT NULL,
  `description` text DEFAULT NULL,
  `latest_version` bigint(20) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `archived_at` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_function_packages_identity` (`identity_key`),
  KEY `idx_function_packages_org` (`org_id`),
  KEY `idx_function_packages_archived` (`archived_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `function_versions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `function_versions` (
  `id` binary(16) NOT NULL,
  `package_id` binary(16) NOT NULL,
  `version` bigint(20) NOT NULL,
  `artifact_digest` varchar(128) NOT NULL,
  `manifest` longtext NOT NULL,
  `runtime` longtext NOT NULL,
  `published_by` binary(16) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_function_versions_seq` (`package_id`,`version`),
  KEY `idx_function_versions_artifact` (`artifact_digest`),
  CONSTRAINT `fk_function_versions_artifact` FOREIGN KEY (`artifact_digest`) REFERENCES `function_artifacts` (`digest`),
  CONSTRAINT `fk_function_versions_package` FOREIGN KEY (`package_id`) REFERENCES `function_packages` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `gates`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `gates` (
  `id` binary(16) NOT NULL,
  `workflow_run_id` binary(16) NOT NULL,
  `node_id` text NOT NULL,
  `kind` varchar(32) NOT NULL,
  `status` varchar(64) NOT NULL,
  `label` text DEFAULT NULL,
  `reason` text DEFAULT NULL,
  `resolved_by` text DEFAULT NULL,
  `resolved_at` bigint(20) DEFAULT NULL,
  `metadata` longtext NOT NULL,
  `data` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_gates_workflow_run` (`workflow_run_id`),
  KEY `idx_gates_status` (`status`),
  KEY `idx_gates_archive` (`created_at`,`resolved_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `idempotency_keys`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `idempotency_keys` (
  `id` binary(16) NOT NULL,
  `scope` varchar(255) NOT NULL,
  `key` varchar(255) NOT NULL,
  `result` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `owner_node_run_id` binary(16) DEFAULT NULL,
  `claimed_at` bigint(20) DEFAULT NULL,
  `completed_at` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `scope` (`scope`,`key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `ingress_admissions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `ingress_admissions` (
  `id` binary(16) NOT NULL,
  `org_scope` varchar(36) NOT NULL,
  `scope` varchar(255) NOT NULL,
  `correlation_key` varchar(255) NOT NULL,
  `generation` bigint(20) NOT NULL,
  `workflow_id` binary(16) DEFAULT NULL,
  `pipeline_id` binary(16) DEFAULT NULL,
  `status` varchar(16) NOT NULL,
  `workflow_run_id` binary(16) DEFAULT NULL,
  `pipeline_run_id` binary(16) DEFAULT NULL,
  `policy` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_ingress_admissions_key` (`org_scope`,`scope`,`correlation_key`),
  KEY `idx_ingress_admissions_workflow` (`workflow_id`),
  KEY `idx_ingress_admissions_pipeline` (`pipeline_id`),
  KEY `idx_ingress_admissions_archive` (`status`,`created_at`,`id`),
  CONSTRAINT `fk_ingress_admissions_pipeline` FOREIGN KEY (`pipeline_id`) REFERENCES `pipelines` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_ingress_admissions_workflow` FOREIGN KEY (`workflow_id`) REFERENCES `workflows` (`id`) ON DELETE CASCADE,
  CONSTRAINT `chk_ingress_admissions_target` CHECK (`workflow_id` is not null <> (`pipeline_id` is not null))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `ingress_control_events`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `ingress_control_events` (
  `id` binary(16) NOT NULL,
  `target_kind` varchar(16) NOT NULL,
  `target_id` binary(16) NOT NULL,
  `owner_scope_kind` varchar(32) NOT NULL,
  `owner_scope_id` binary(16) DEFAULT NULL,
  `gate_mode` varchar(32) NOT NULL,
  `source` varchar(128) NOT NULL,
  `event_id` varchar(512) NOT NULL,
  `event_type` varchar(256) NOT NULL,
  `correlation_key` varchar(255) NOT NULL,
  `payload` longtext NOT NULL,
  `provenance` longtext NOT NULL,
  `occurred_at` bigint(20) DEFAULT NULL,
  `state` varchar(32) NOT NULL,
  `reviewed_by` binary(16) DEFAULT NULL,
  `last_error` text DEFAULT NULL,
  `received_at` bigint(20) NOT NULL,
  `resolved_at` bigint(20) DEFAULT NULL,
  `adapter` longtext DEFAULT NULL,
  `caller_org_id` binary(16) DEFAULT NULL,
  `claim_token` binary(16) DEFAULT NULL,
  `claimed_until` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_ingress_control_event_dedupe` (`target_kind`,`target_id`,`source`,`event_id`),
  KEY `idx_ingress_control_events_queue` (`target_kind`,`target_id`,`state`,`received_at`,`id`),
  KEY `idx_ingress_control_events_scope` (`owner_scope_kind`,`owner_scope_id`,`received_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `ingress_control_gates`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `ingress_control_gates` (
  `target_kind` varchar(16) NOT NULL,
  `target_id` binary(16) NOT NULL,
  `owner_scope_kind` varchar(32) NOT NULL,
  `owner_scope_id` binary(16) DEFAULT NULL,
  `mode` varchar(32) NOT NULL,
  `updated_by` binary(16) DEFAULT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`target_kind`,`target_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `ingress_events`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `ingress_events` (
  `id` binary(16) NOT NULL,
  `admission_id` binary(16) NOT NULL,
  `sequence` bigint(20) NOT NULL,
  `generation` bigint(20) NOT NULL,
  `source` varchar(191) NOT NULL,
  `event_id` varchar(512) NOT NULL,
  `event_type` varchar(255) NOT NULL,
  `correlation_key` varchar(255) NOT NULL,
  `payload` longtext NOT NULL,
  `occurred_at` bigint(20) DEFAULT NULL,
  `received_at` bigint(20) NOT NULL,
  `disposition` varchar(32) NOT NULL,
  `queue_state` varchar(16) NOT NULL,
  `claim_token` binary(16) DEFAULT NULL,
  `promoted_generation` bigint(20) DEFAULT NULL,
  `workflow_run_id` binary(16) DEFAULT NULL,
  `pipeline_run_id` binary(16) DEFAULT NULL,
  `provenance` longtext NOT NULL DEFAULT '{}',
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_ingress_events_dedup` (`admission_id`,`source`,`event_id`),
  UNIQUE KEY `idx_ingress_events_sequence` (`admission_id`,`sequence`),
  KEY `idx_ingress_events_fifo` (`admission_id`,`queue_state`,`sequence`),
  KEY `idx_ingress_events_archive` (`received_at`,`admission_id`,`id`),
  CONSTRAINT `fk_ingress_events_admission` FOREIGN KEY (`admission_id`) REFERENCES `ingress_admissions` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `notification_conversations`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `notification_conversations` (
  `id` binary(16) NOT NULL,
  `interaction_id` binary(16) NOT NULL,
  `delivery_id` binary(16) NOT NULL,
  `org_scope` varchar(255) NOT NULL,
  `source` varchar(255) NOT NULL,
  `scope` varchar(255) NOT NULL,
  `correlation_key` varchar(255) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uq_notification_conversation` (`org_scope`,`source`,`scope`,`correlation_key`) USING HASH,
  KEY `idx_notification_conversations_interaction` (`interaction_id`,`created_at`),
  KEY `idx_notification_conversations_delivery` (`delivery_id`),
  CONSTRAINT `fk_notification_conversations_delivery` FOREIGN KEY (`delivery_id`) REFERENCES `notification_deliveries` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_notification_conversations_interaction` FOREIGN KEY (`interaction_id`) REFERENCES `notification_interactions` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `notification_deliveries`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `notification_deliveries` (
  `id` binary(16) NOT NULL,
  `notification_id` binary(16) NOT NULL,
  `policy_id` binary(16) DEFAULT NULL,
  `channel` varchar(32) NOT NULL,
  `target` text DEFAULT NULL,
  `status` varchar(32) NOT NULL DEFAULT 'pending',
  `attempts` bigint(20) NOT NULL DEFAULT 0,
  `last_error` text DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `dedupe_key` varchar(255) DEFAULT NULL,
  `command_json` longtext DEFAULT NULL,
  `published_at` bigint(20) DEFAULT NULL,
  `claimed_by` varchar(255) DEFAULT NULL,
  `claimed_until` bigint(20) DEFAULT NULL,
  `workflow_run_id` char(36) DEFAULT NULL,
  `response_json` longtext DEFAULT NULL,
  `provider` varchar(255) DEFAULT NULL,
  `provider_function` varchar(255) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_notification_deliveries_dedupe` (`dedupe_key`),
  KEY `idx_notification_deliveries_status` (`status`,`created_at`),
  KEY `idx_notification_deliveries_archive` (`status`,`created_at`),
  KEY `idx_notification_deliveries_claim` (`published_at`,`claimed_until`,`updated_at`),
  KEY `idx_notification_deliveries_workflow_run` (`workflow_run_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `notification_interactions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `notification_interactions` (
  `id` binary(16) NOT NULL,
  `notification_id` binary(16) NOT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `target_json` longtext NOT NULL,
  `actions_json` longtext NOT NULL,
  `state` varchar(32) NOT NULL DEFAULT 'open',
  `resolved_action` varchar(255) DEFAULT NULL,
  `resolved_by` binary(16) DEFAULT NULL,
  `resolved_at` bigint(20) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `notification_id` (`notification_id`),
  KEY `idx_notification_interactions_resolved_by` (`resolved_by`),
  CONSTRAINT `fk_notification_interactions_notification` FOREIGN KEY (`notification_id`) REFERENCES `notifications` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_notification_interactions_user` FOREIGN KEY (`resolved_by`) REFERENCES `users` (`id`) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `notification_policies`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `notification_policies` (
  `id` binary(16) NOT NULL,
  `workflow_id` binary(16) DEFAULT NULL,
  `name` text NOT NULL,
  `event` varchar(64) NOT NULL,
  `severity` varchar(32) NOT NULL DEFAULT 'warning',
  `channel` varchar(32) NOT NULL DEFAULT 'in_app',
  `target` text DEFAULT NULL,
  `threshold_seconds` bigint(20) DEFAULT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `managed_by` varchar(64) DEFAULT NULL,
  `configuration` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `provider` varchar(255) DEFAULT NULL,
  `provider_function` varchar(255) DEFAULT NULL,
  `interactive` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_notification_policies_lookup` (`enabled`,`event`,`workflow_id`),
  KEY `idx_notification_policies_org` (`org_id`,`workflow_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `notification_receipts`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `notification_receipts` (
  `notification_id` binary(16) NOT NULL,
  `user_id` binary(16) NOT NULL,
  `read_at` bigint(20) DEFAULT NULL,
  `dismissed_at` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`notification_id`,`user_id`),
  KEY `idx_notification_receipts_user` (`user_id`,`dismissed_at`,`read_at`),
  CONSTRAINT `fk_notification_receipts_notification` FOREIGN KEY (`notification_id`) REFERENCES `notifications` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `notifications`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `notifications` (
  `id` binary(16) NOT NULL,
  `workflow_run_id` binary(16) DEFAULT NULL,
  `workflow_node_id` text DEFAULT NULL,
  `channel` text NOT NULL,
  `severity` text NOT NULL,
  `title` text NOT NULL,
  `body` text DEFAULT NULL,
  `target` text DEFAULT NULL,
  `metadata` longtext NOT NULL,
  `read_at` bigint(20) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `dedupe_key` varchar(255) DEFAULT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `source_resource_type` varchar(64) DEFAULT NULL,
  `source_resource_id` binary(16) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_notifications_dedupe_key` (`dedupe_key`),
  KEY `idx_notifications_unread` (`read_at`,`created_at`),
  KEY `idx_notifications_org_created` (`org_id`,`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_adapter_poll_dispatches`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_adapter_poll_dispatches` (
  `id` binary(16) NOT NULL,
  `adapter_id` binary(16) NOT NULL,
  `adapter_revision` bigint(20) NOT NULL,
  `profile_id` binary(16) NOT NULL,
  `claim_owner` text NOT NULL,
  `command` longtext NOT NULL,
  `state` varchar(32) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `dry_run` tinyint(1) NOT NULL DEFAULT 0,
  `deadline_at` bigint(20) NOT NULL DEFAULT 0,
  `result` longtext DEFAULT NULL,
  `last_error` longtext DEFAULT NULL,
  `publication_token` binary(16) DEFAULT NULL,
  `publication_until` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_adapter_poll_dispatches_adapter` (`adapter_id`,`state`),
  KEY `idx_adapter_poll_dispatches_adapter_created` (`adapter_id`,`created_at`,`id`),
  CONSTRAINT `fk_adapter_poll_dispatch_adapter` FOREIGN KEY (`adapter_id`) REFERENCES `orchestration_adapters` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_adapter_polls`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_adapter_polls` (
  `adapter_id` binary(16) NOT NULL,
  `revision` bigint(20) NOT NULL,
  `checkpoint` text NOT NULL,
  `next_poll_at` bigint(20) NOT NULL,
  `claimed_by` text DEFAULT NULL,
  `claimed_until` bigint(20) DEFAULT NULL,
  `last_attempt_at` bigint(20) DEFAULT NULL,
  `last_success_at` bigint(20) DEFAULT NULL,
  `last_error` text DEFAULT NULL,
  PRIMARY KEY (`adapter_id`),
  KEY `idx_orchestration_adapter_polls_due` (`next_poll_at`,`claimed_until`),
  CONSTRAINT `fk_orchestration_adapter_poll` FOREIGN KEY (`adapter_id`) REFERENCES `orchestration_adapters` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_adapter_revisions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_adapter_revisions` (
  `id` binary(16) NOT NULL,
  `adapter_id` binary(16) NOT NULL,
  `revision` bigint(20) NOT NULL,
  `kind_version` varchar(255) NOT NULL,
  `configuration` longtext NOT NULL,
  `identity_configuration` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `actor_id` binary(16) DEFAULT NULL,
  `transport` text NOT NULL DEFAULT 'webhook',
  `authentication` text NOT NULL DEFAULT '{"kind":"secrets","secret_bindings":{}}',
  `schema_digest` varchar(80) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_orchestration_adapter_revision` (`adapter_id`,`revision`),
  CONSTRAINT `fk_orchestration_adapter_revision` FOREIGN KEY (`adapter_id`) REFERENCES `orchestration_adapters` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_adapters`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_adapters` (
  `id` binary(16) NOT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `name` varchar(255) NOT NULL,
  `kind` varchar(255) NOT NULL,
  `current_revision` bigint(20) NOT NULL,
  `enabled` tinyint(1) NOT NULL,
  `endpoint_identity` varchar(255) NOT NULL,
  `has_admitted_binding` tinyint(1) NOT NULL DEFAULT 0,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `platform_owner` tinyint(4) GENERATED ALWAYS AS (case when `org_id` is null then 1 else NULL end) STORED,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_orchestration_adapter_endpoint` (`endpoint_identity`),
  UNIQUE KEY `idx_orchestration_adapter_org_name` (`org_id`,`name`),
  UNIQUE KEY `idx_orchestration_adapter_platform_name` (`platform_owner`,`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_bindings`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_bindings` (
  `id` binary(16) NOT NULL,
  `admission_id` binary(16) NOT NULL,
  `generation` bigint(20) NOT NULL,
  `pipeline_revision` bigint(20) NOT NULL,
  `pipeline_digest` varchar(80) NOT NULL,
  `policy` longtext NOT NULL,
  `status` varchar(32) NOT NULL,
  `current_phase` varchar(255) DEFAULT NULL,
  `current_attempt` bigint(20) NOT NULL DEFAULT 0,
  `current_epoch` bigint(20) NOT NULL DEFAULT 0,
  `restart_member` varchar(255) DEFAULT NULL,
  `resume_existing_epoch` tinyint(1) NOT NULL DEFAULT 0,
  `subject_revision` varchar(512) DEFAULT NULL,
  `resources` longtext NOT NULL,
  `budgets` longtext NOT NULL,
  `last_reduced_sequence` bigint(20) NOT NULL DEFAULT 0,
  `version` bigint(20) NOT NULL DEFAULT 0,
  `reducer_lease_owner` varchar(255) DEFAULT NULL,
  `reducer_leased_until` bigint(20) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `finished_at` bigint(20) DEFAULT NULL,
  `adapter_id` binary(16) DEFAULT NULL,
  `adapter_revision` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_orchestration_generation` (`admission_id`,`generation`),
  KEY `idx_orchestration_bindings_claim` (`status`,`reducer_leased_until`,`updated_at`),
  KEY `idx_orchestration_bindings_adapter` (`adapter_id`,`adapter_revision`),
  KEY `idx_orchestration_bindings_archive` (`status`,`created_at`,`id`),
  CONSTRAINT `fk_orchestration_admission` FOREIGN KEY (`admission_id`) REFERENCES `ingress_admissions` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_commands`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_commands` (
  `id` binary(16) NOT NULL,
  `binding_id` binary(16) NOT NULL,
  `epoch` bigint(20) NOT NULL,
  `command_type` varchar(64) NOT NULL,
  `operation_key` varchar(512) NOT NULL,
  `payload` longtext NOT NULL,
  `status` varchar(32) NOT NULL,
  `attempts` bigint(20) NOT NULL DEFAULT 0,
  `claimed_by` varchar(255) DEFAULT NULL,
  `claimed_until` bigint(20) DEFAULT NULL,
  `result` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_orchestration_command_key` (`binding_id`,`operation_key`),
  KEY `idx_orchestration_commands_claim` (`status`,`claimed_until`,`created_at`),
  KEY `idx_orchestration_commands_archive` (`status`,`created_at`,`binding_id`,`id`),
  CONSTRAINT `fk_orchestration_command_binding` FOREIGN KEY (`binding_id`) REFERENCES `orchestration_bindings` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_correlation_aliases`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_correlation_aliases` (
  `id` binary(16) NOT NULL,
  `binding_id` binary(16) NOT NULL,
  `org_scope` varchar(36) NOT NULL,
  `source` varchar(128) NOT NULL,
  `scope` varchar(255) NOT NULL,
  `correlation_key` varchar(255) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uq_orchestration_alias_identity` (`org_scope`,`source`,`scope`,`correlation_key`),
  KEY `idx_orchestration_aliases_binding` (`binding_id`,`created_at`),
  CONSTRAINT `fk_orchestration_alias_binding` FOREIGN KEY (`binding_id`) REFERENCES `orchestration_bindings` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_debug_controls`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_debug_controls` (
  `pipeline_id` binary(16) NOT NULL,
  `paused` tinyint(1) NOT NULL,
  `steps` bigint(20) NOT NULL,
  PRIMARY KEY (`pipeline_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_epochs`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_epochs` (
  `id` binary(16) NOT NULL,
  `binding_id` binary(16) NOT NULL,
  `epoch` bigint(20) NOT NULL,
  `pipeline_run_id` binary(16) DEFAULT NULL,
  `start_member` varchar(255) DEFAULT NULL,
  `parameters` longtext NOT NULL,
  `status` varchar(32) NOT NULL,
  `reason` text NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `started_at` bigint(20) DEFAULT NULL,
  `finished_at` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_orchestration_epoch` (`binding_id`,`epoch`),
  UNIQUE KEY `idx_orchestration_epoch_run` (`pipeline_run_id`),
  KEY `idx_orchestration_epochs_archive` (`created_at`,`binding_id`,`id`),
  CONSTRAINT `fk_orchestration_epoch_binding` FOREIGN KEY (`binding_id`) REFERENCES `orchestration_bindings` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_orchestration_epoch_run` FOREIGN KEY (`pipeline_run_id`) REFERENCES `pipeline_runs` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_event_reductions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_event_reductions` (
  `id` binary(16) NOT NULL,
  `binding_id` binary(16) NOT NULL,
  `inbox_event_id` binary(16) NOT NULL,
  `sequence` bigint(20) NOT NULL,
  `matched_intents` longtext NOT NULL,
  `winner` varchar(255) DEFAULT NULL,
  `suppressed_intents` longtext NOT NULL,
  `binding_version` bigint(20) NOT NULL,
  `disposition` varchar(64) NOT NULL,
  `detail` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_orchestration_reduction_event` (`inbox_event_id`),
  UNIQUE KEY `idx_orchestration_reduction_sequence` (`binding_id`,`sequence`),
  KEY `idx_orchestration_reductions_archive` (`created_at`,`binding_id`,`id`),
  CONSTRAINT `fk_orchestration_reduction_binding` FOREIGN KEY (`binding_id`) REFERENCES `orchestration_bindings` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_orchestration_reduction_event` FOREIGN KEY (`inbox_event_id`) REFERENCES `ingress_events` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_evidence`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_evidence` (
  `id` binary(16) NOT NULL,
  `binding_id` binary(16) NOT NULL,
  `epoch` bigint(20) DEFAULT NULL,
  `kind` varchar(255) NOT NULL,
  `subject_revision` varchar(512) DEFAULT NULL,
  `payload` longtext NOT NULL,
  `source_event_id` binary(16) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_orchestration_evidence_binding` (`binding_id`,`created_at`),
  KEY `idx_orchestration_evidence_source_event` (`source_event_id`),
  KEY `idx_orchestration_evidence_archive` (`created_at`,`binding_id`,`id`),
  CONSTRAINT `fk_orchestration_evidence_binding` FOREIGN KEY (`binding_id`) REFERENCES `orchestration_bindings` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_orchestration_evidence_event` FOREIGN KEY (`source_event_id`) REFERENCES `ingress_events` (`id`) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `orchestration_pending_intents`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `orchestration_pending_intents` (
  `id` binary(16) NOT NULL,
  `binding_id` binary(16) NOT NULL,
  `intent` varchar(255) NOT NULL,
  `priority` bigint(20) NOT NULL,
  `source_event_ids` longtext NOT NULL,
  `latest_payload` longtext NOT NULL,
  `wake_at` bigint(20) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_orchestration_pending_intent` (`binding_id`,`intent`),
  KEY `idx_orchestration_pending_wake` (`wake_at`),
  KEY `idx_orchestration_intents_archive` (`created_at`,`binding_id`,`id`),
  CONSTRAINT `fk_orchestration_pending_binding` FOREIGN KEY (`binding_id`) REFERENCES `orchestration_bindings` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `org_resource_groups`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `org_resource_groups` (
  `org_id` binary(16) NOT NULL,
  `backend` varchar(32) NOT NULL,
  `kind` varchar(32) NOT NULL,
  `desired` bigint(20) NOT NULL,
  `dedicated` tinyint(1) NOT NULL DEFAULT 1,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`org_id`,`backend`,`kind`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `org_usage_ledger`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `org_usage_ledger` (
  `id` binary(16) NOT NULL,
  `org_id` binary(16) NOT NULL,
  `backend` varchar(32) NOT NULL,
  `kind` varchar(32) NOT NULL,
  `node_count` bigint(20) NOT NULL,
  `sampled_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_org_usage_unique` (`org_id`,`backend`,`kind`,`sampled_at`),
  KEY `idx_org_usage_org_time` (`org_id`,`sampled_at`),
  KEY `idx_org_usage_archive` (`sampled_at`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `organizations`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `organizations` (
  `id` binary(16) NOT NULL,
  `name` varchar(255) NOT NULL,
  `slug` varchar(255) NOT NULL,
  `disabled` tinyint(1) NOT NULL,
  `max_nodes_json` text NOT NULL,
  `max_monthly_cents` bigint(20) NOT NULL DEFAULT 0,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `slug` (`slug`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `pipeline_member_attempts`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `pipeline_member_attempts` (
  `id` binary(16) NOT NULL,
  `pipeline_run_id` binary(16) NOT NULL,
  `member_key` varchar(255) NOT NULL,
  `workflow_id` binary(16) NOT NULL,
  `attempt` bigint(20) NOT NULL,
  `workflow_run_id` binary(16) DEFAULT NULL,
  `status` varchar(32) NOT NULL,
  `parameters` longtext NOT NULL,
  `result` longtext NOT NULL,
  `message` text DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `started_at` bigint(20) DEFAULT NULL,
  `finished_at` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uq_pipeline_member_attempt` (`pipeline_run_id`,`member_key`,`attempt`),
  UNIQUE KEY `uq_pipeline_member_workflow_run` (`workflow_run_id`),
  KEY `idx_pipeline_member_attempts_run` (`pipeline_run_id`,`member_key`,`attempt`),
  KEY `idx_pipeline_member_attempts_archive` (`created_at`,`pipeline_run_id`,`id`),
  CONSTRAINT `fk_pipeline_member_attempt_run` FOREIGN KEY (`pipeline_run_id`) REFERENCES `pipeline_runs` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_pipeline_member_attempt_workflow_run` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `pipeline_revisions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `pipeline_revisions` (
  `id` binary(16) NOT NULL,
  `pipeline_id` binary(16) NOT NULL,
  `revision` bigint(20) NOT NULL,
  `digest` varchar(72) NOT NULL,
  `name` varchar(255) NOT NULL,
  `description` text DEFAULT NULL,
  `graph` longtext NOT NULL,
  `concurrency` longtext NOT NULL,
  `defaults` longtext NOT NULL,
  `metadata` longtext NOT NULL,
  `source` varchar(32) NOT NULL DEFAULT 'api',
  `actor_id` binary(16) DEFAULT NULL,
  `actor_kind` varchar(64) NOT NULL DEFAULT 'unknown',
  `note` text DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_pipeline_revisions_seq` (`pipeline_id`,`revision`),
  KEY `idx_pipeline_revisions_created` (`pipeline_id`,`created_at`),
  CONSTRAINT `pipeline_revisions_ibfk_1` FOREIGN KEY (`pipeline_id`) REFERENCES `pipelines` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `pipeline_runs`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `pipeline_runs` (
  `id` binary(16) NOT NULL,
  `pipeline_id` binary(16) NOT NULL,
  `pipeline_snapshot` longtext DEFAULT NULL,
  `status` varchar(64) NOT NULL,
  `parameters` longtext NOT NULL,
  `state` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `started_at` bigint(20) DEFAULT NULL,
  `finished_at` bigint(20) DEFAULT NULL,
  `message` text DEFAULT NULL,
  `trigger_source_kind` text DEFAULT NULL,
  `trigger_actor_type` text DEFAULT NULL,
  `trigger_actor_replica_id` binary(16) DEFAULT NULL,
  `trigger_actor_display_name` text DEFAULT NULL,
  `trigger_metadata` text NOT NULL DEFAULT '{}',
  `orchestration_binding_id` binary(16) DEFAULT NULL,
  `execution_epoch` bigint(20) DEFAULT NULL,
  `start_member` varchar(255) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_pipeline_runs_orchestration` (`orchestration_binding_id`,`execution_epoch`),
  KEY `pipeline_id` (`pipeline_id`),
  KEY `idx_pipeline_runs_status` (`status`),
  KEY `idx_pipeline_runs_archive` (`status`,`created_at`),
  CONSTRAINT `pipeline_runs_ibfk_1` FOREIGN KEY (`pipeline_id`) REFERENCES `pipelines` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `pipeline_trigger_firings`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `pipeline_trigger_firings` (
  `id` binary(16) NOT NULL,
  `trigger_id` binary(16) NOT NULL,
  `fire_key` varchar(255) NOT NULL,
  `pipeline_run_id` binary(16) DEFAULT NULL,
  `scheduler_id` text NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `outcome` varchar(32) NOT NULL DEFAULT 'fired',
  PRIMARY KEY (`id`),
  UNIQUE KEY `trigger_id` (`trigger_id`,`fire_key`),
  KEY `pipeline_run_id` (`pipeline_run_id`),
  KEY `idx_pipeline_trigger_firings_archive` (`created_at`,`id`),
  CONSTRAINT `pipeline_trigger_firings_ibfk_1` FOREIGN KEY (`trigger_id`) REFERENCES `pipeline_triggers` (`id`) ON DELETE CASCADE,
  CONSTRAINT `pipeline_trigger_firings_ibfk_2` FOREIGN KEY (`pipeline_run_id`) REFERENCES `pipeline_runs` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `pipeline_triggers`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `pipeline_triggers` (
  `id` binary(16) NOT NULL,
  `pipeline_id` binary(16) NOT NULL,
  `kind` varchar(64) NOT NULL,
  `enabled` tinyint(1) NOT NULL,
  `configuration` longtext NOT NULL,
  `next_execution` bigint(20) DEFAULT NULL,
  `blackout_start` bigint(20) DEFAULT NULL,
  `blackout_end` bigint(20) DEFAULT NULL,
  `metadata` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `pipeline_id` (`pipeline_id`),
  KEY `idx_pipeline_triggers_due` (`enabled`,`kind`,`next_execution`),
  CONSTRAINT `pipeline_triggers_ibfk_1` FOREIGN KEY (`pipeline_id`) REFERENCES `pipelines` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `pipelines`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `pipelines` (
  `id` binary(16) NOT NULL,
  `name` text NOT NULL,
  `description` text DEFAULT NULL,
  `workflow_ids` longtext DEFAULT NULL,
  `defaults` longtext NOT NULL,
  `metadata` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `member_failure_modes` longtext DEFAULT NULL,
  `graph` longtext NOT NULL DEFAULT '{"version":0,"members":[],"links":[],"joins":{}}',
  `concurrency` longtext NOT NULL DEFAULT '{"max_concurrent_runs":0,"on_conflict":"allow"}',
  `resource_key` varchar(512) DEFAULT NULL,
  `namespace` varchar(512) DEFAULT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`),
  KEY `idx_pipelines_org` (`org_id`),
  KEY `idx_pipelines_resource_key` (`resource_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `replica_provider_registrations`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `replica_provider_registrations` (
  `replica_id` binary(16) NOT NULL,
  `provider_name` text NOT NULL,
  `provider_json` text NOT NULL,
  `first_registered_at` bigint(20) NOT NULL,
  `last_registered_at` bigint(20) NOT NULL,
  `last_heartbeat_at` bigint(20) NOT NULL,
  PRIMARY KEY (`replica_id`,`provider_name`(191)),
  KEY `idx_replica_provider_registrations_replica` (`replica_id`),
  CONSTRAINT `fk_replica_provider_registrations_replica` FOREIGN KEY (`replica_id`) REFERENCES `replicas` (`replica_id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `replica_samples`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `replica_samples` (
  `id` binary(16) NOT NULL,
  `replica_id` binary(16) NOT NULL,
  `sampled_at` bigint(20) NOT NULL,
  `data` text NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_replica_samples_replica` (`replica_id`,`sampled_at`),
  CONSTRAINT `fk_replica_samples_replica` FOREIGN KEY (`replica_id`) REFERENCES `replicas` (`replica_id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `replicas`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `replicas` (
  `replica_id` binary(16) NOT NULL,
  `replica_type` text NOT NULL,
  `instance_id` text NOT NULL,
  `runtime_id` text NOT NULL,
  `status` text NOT NULL DEFAULT 'live',
  `display_name` text DEFAULT NULL,
  `host` text DEFAULT NULL,
  `port` bigint(20) DEFAULT NULL,
  `base_path` text DEFAULT NULL,
  `observed_ip` text DEFAULT NULL,
  `attributes` text NOT NULL,
  `first_seen_at` bigint(20) NOT NULL,
  `last_heartbeat_at` bigint(20) NOT NULL,
  `last_seen_at` bigint(20) NOT NULL,
  `offline_at` bigint(20) DEFAULT NULL,
  `version` text DEFAULT NULL,
  `registered_by_principal_id` binary(16) DEFAULT NULL,
  `registered_by_kind` text DEFAULT NULL,
  `registered_by_org_id` binary(16) DEFAULT NULL,
  `kicked_at` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`replica_id`),
  UNIQUE KEY `uq_replicas_instance_runtime` (`instance_id`(191),`runtime_id`(191)),
  KEY `idx_replicas_type_status` (`replica_type`(32),`status`(32),`last_heartbeat_at`),
  KEY `idx_replicas_instance` (`instance_id`(191),`runtime_id`(191)),
  KEY `idx_replicas_owner_kicked` (`registered_by_principal_id`,`kicked_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `resource_grants`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `resource_grants` (
  `id` binary(16) NOT NULL,
  `resource_type` varchar(64) NOT NULL,
  `resource_id` binary(16) NOT NULL,
  `principal_type` varchar(32) NOT NULL,
  `principal_id` binary(16) NOT NULL,
  `permission` varchar(32) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `resource_type` (`resource_type`,`resource_id`,`principal_type`,`principal_id`),
  KEY `idx_resource_grants_resource` (`resource_type`,`resource_id`),
  KEY `idx_resource_grants_principal` (`principal_type`,`principal_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `resource_ownership`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `resource_ownership` (
  `resource_type` varchar(64) NOT NULL,
  `resource_id` binary(16) NOT NULL,
  `tenant_scope_kind` varchar(32) NOT NULL,
  `tenant_scope_id` binary(16) DEFAULT NULL,
  `owner_scope_kind` varchar(32) NOT NULL,
  `owner_scope_id` binary(16) DEFAULT NULL,
  `created_by` binary(16) DEFAULT NULL,
  `authz_version` bigint(20) NOT NULL DEFAULT 1,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`resource_type`,`resource_id`),
  KEY `idx_resource_ownership_owner` (`owner_scope_kind`,`owner_scope_id`),
  KEY `idx_resource_ownership_tenant` (`tenant_scope_kind`,`tenant_scope_id`),
  CONSTRAINT `CONSTRAINT_1` CHECK (`resource_type` in ('workflow','pipeline','function_package','console_session','setting','execution_profile','orchestration_adapter','library_file','notification_policy','workspace')),
  CONSTRAINT `CONSTRAINT_2` CHECK (`tenant_scope_kind` in ('platform','organization')),
  CONSTRAINT `CONSTRAINT_3` CHECK (`tenant_scope_kind` <> 'platform' or `owner_scope_kind` = 'platform'),
  CONSTRAINT `CONSTRAINT_4` CHECK (`owner_scope_kind` in ('platform','organization','team','user')),
  CONSTRAINT `CONSTRAINT_5` CHECK (`tenant_scope_kind` = 'platform' and `tenant_scope_id` is null or `tenant_scope_kind` <> 'platform' and `tenant_scope_id` is not null),
  CONSTRAINT `CONSTRAINT_6` CHECK (`owner_scope_kind` = 'platform' and `owner_scope_id` is null or `owner_scope_kind` <> 'platform' and `owner_scope_id` is not null)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `role_assignments`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `role_assignments` (
  `principal_kind` varchar(32) NOT NULL,
  `principal_id` binary(16) NOT NULL,
  `scope_key` varchar(96) NOT NULL,
  `role` varchar(32) NOT NULL,
  `created_by` binary(16) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`principal_kind`,`principal_id`,`scope_key`),
  KEY `idx_role_assignments_principal` (`principal_kind`,`principal_id`),
  KEY `idx_role_assignments_scope` (`scope_key`),
  CONSTRAINT `CONSTRAINT_1` CHECK (`principal_kind` in ('user','service')),
  CONSTRAINT `CONSTRAINT_2` CHECK (`scope_key` = 'platform' or `scope_key` like 'organization:%' or `scope_key` like 'team:%'),
  CONSTRAINT `CONSTRAINT_3` CHECK (`scope_key` = 'platform' and `role` in ('member','auditor','operator','admin') or `scope_key` <> 'platform' and `role` in ('member','operator','admin','owner')),
  CONSTRAINT `human_platform_role` CHECK (`principal_kind` <> 'user' or `scope_key` <> 'platform' or `role` = 'admin')
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `service_accounts`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `service_accounts` (
  `id` binary(16) NOT NULL,
  `name` varchar(255) NOT NULL,
  `disabled` tinyint(1) NOT NULL,
  `created_by` binary(16) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `name` (`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `settings`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `settings` (
  `kind` varchar(64) NOT NULL,
  `scope` varchar(255) NOT NULL,
  `name` varchar(255) NOT NULL,
  `value` longblob NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `id` binary(16) DEFAULT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `platform_owner` tinyint(4) GENERATED ALWAYS AS (case when `org_id` is null then 1 else NULL end) STORED,
  UNIQUE KEY `idx_settings_id` (`id`),
  UNIQUE KEY `idx_settings_org_alias` (`org_id`,`kind`,`scope`,`name`),
  UNIQUE KEY `idx_settings_platform_alias` (`platform_owner`,`kind`,`scope`,`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `teams`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `teams` (
  `id` binary(16) NOT NULL,
  `name` varchar(255) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `scope_kind` varchar(32) NOT NULL DEFAULT 'platform',
  `scope_id` binary(16) DEFAULT NULL,
  `scope_key` varchar(64) GENERATED ALWAYS AS (case when `scope_kind` = 'platform' then 'platform' else concat('organization:',hex(`scope_id`)) end) STORED,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_teams_scope_name` (`scope_key`,`name`),
  CONSTRAINT `teams_scope_check` CHECK (`scope_kind` = 'platform' and `scope_id` is null or `scope_kind` = 'organization' and `scope_id` is not null)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `user_identities`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `user_identities` (
  `id` binary(16) NOT NULL,
  `user_id` binary(16) NOT NULL,
  `provider` varchar(64) NOT NULL,
  `subject` varchar(255) NOT NULL,
  `password_hash` text DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `provider` (`provider`,`subject`),
  KEY `idx_user_identities_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `users`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `users` (
  `id` binary(16) NOT NULL,
  `username` varchar(255) NOT NULL,
  `email` text DEFAULT NULL,
  `disabled` tinyint(1) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `username` (`username`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_ai_usage`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_ai_usage` (
  `event_id` binary(16) NOT NULL,
  `effect_id` binary(16) NOT NULL,
  `workflow_run_id` binary(16) NOT NULL,
  `workflow_id` binary(16) NOT NULL,
  `node_id` text DEFAULT NULL,
  `attempt` bigint(20) NOT NULL,
  `provider` text NOT NULL,
  `model` text NOT NULL,
  `input_tokens` bigint(20) NOT NULL,
  `cached_input_tokens` bigint(20) NOT NULL,
  `cache_creation_input_tokens` bigint(20) NOT NULL,
  `output_tokens` bigint(20) NOT NULL,
  `reasoning_tokens` bigint(20) NOT NULL,
  `cost_microusd` bigint(20) DEFAULT NULL,
  `cost_source` text DEFAULT NULL,
  `recorded_at` bigint(20) NOT NULL,
  PRIMARY KEY (`event_id`),
  KEY `idx_workflow_ai_usage_run` (`workflow_run_id`,`recorded_at`),
  KEY `idx_workflow_ai_usage_workflow` (`workflow_id`,`recorded_at`),
  KEY `idx_workflow_ai_usage_effect` (`effect_id`),
  CONSTRAINT `fk_workflow_ai_usage_effect` FOREIGN KEY (`effect_id`) REFERENCES `workflow_effects` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_workflow_ai_usage_run` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_workflow_ai_usage_workflow` FOREIGN KEY (`workflow_id`) REFERENCES `workflows` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_continuations`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_continuations` (
  `id` binary(16) NOT NULL,
  `workflow_run_id` binary(16) NOT NULL,
  `module_version` bigint(20) NOT NULL,
  `continuation_json` longtext NOT NULL,
  `status` varchar(64) NOT NULL,
  `version` bigint(20) NOT NULL DEFAULT 0,
  `ready_at` bigint(20) DEFAULT NULL,
  `claimed_by` text DEFAULT NULL,
  `claimed_until` bigint(20) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_workflow_continuations_runnable` (`status`,`ready_at`,`id`),
  KEY `idx_workflow_continuations_run` (`workflow_run_id`,`created_at`),
  CONSTRAINT `fk_workflow_continuations_run` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_cooldowns`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_cooldowns` (
  `name` varchar(255) NOT NULL,
  `last_run_at` bigint(20) NOT NULL,
  PRIMARY KEY (`name`),
  KEY `idx_workflow_cooldowns_retention` (`last_run_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_cursor_frames`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_cursor_frames` (
  `workflow_run_id` binary(16) NOT NULL,
  `cursor_id` binary(16) NOT NULL,
  `frame_kind` varchar(64) NOT NULL,
  `position` bigint(20) NOT NULL DEFAULT 0,
  `node_id` varchar(512) DEFAULT NULL,
  `frame_json` text NOT NULL,
  PRIMARY KEY (`workflow_run_id`,`cursor_id`,`frame_kind`,`position`),
  KEY `idx_workflow_cursor_frames_kind` (`workflow_run_id`,`frame_kind`,`node_id`),
  CONSTRAINT `workflow_cursor_frames_ibfk_1` FOREIGN KEY (`workflow_run_id`, `cursor_id`) REFERENCES `workflow_run_cursors` (`workflow_run_id`, `cursor_id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_effect_dispatches`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_effect_dispatches` (
  `id` binary(16) NOT NULL,
  `effect_id` binary(16) NOT NULL,
  `dedupe_key` varchar(512) NOT NULL,
  `command_json` longtext NOT NULL,
  `attempts` bigint(20) NOT NULL DEFAULT 0,
  `published_at` bigint(20) DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `last_error` text DEFAULT NULL,
  `claimed_by` text DEFAULT NULL,
  `claimed_until` bigint(20) DEFAULT NULL,
  `available_at` bigint(20) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `dedupe_key` (`dedupe_key`),
  KEY `idx_workflow_effect_dispatches_effect` (`effect_id`),
  KEY `idx_workflow_effect_dispatches_pending` (`published_at`,`available_at`,`created_at`,`id`),
  CONSTRAINT `fk_workflow_effect_dispatches_effect` FOREIGN KEY (`effect_id`) REFERENCES `workflow_effects` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_effect_output_events`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_effect_output_events` (
  `event_id` binary(16) NOT NULL,
  `effect_id` binary(16) NOT NULL,
  `attempt` bigint(20) NOT NULL,
  `output_json` text NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`event_id`),
  KEY `idx_workflow_effect_output_effect` (`effect_id`,`created_at`,`event_id`),
  CONSTRAINT `fk_workflow_effect_output_effect` FOREIGN KEY (`effect_id`) REFERENCES `workflow_effects` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_effects`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_effects` (
  `id` binary(16) NOT NULL,
  `version` bigint(20) NOT NULL,
  `continuation_id` binary(16) NOT NULL,
  `sequence` bigint(20) NOT NULL,
  `attempt` bigint(20) NOT NULL DEFAULT 0,
  `request_json` longtext NOT NULL,
  `status` varchar(64) NOT NULL,
  `result_json` longtext DEFAULT NULL,
  `message` text DEFAULT NULL,
  `idempotency_key` varchar(512) NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `finished_at` bigint(20) DEFAULT NULL,
  `current_executor_replica_id` binary(16) DEFAULT NULL,
  `last_executor_replica_id` binary(16) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_workflow_effects_sequence` (`continuation_id`,`sequence`),
  KEY `idx_workflow_effects_pending` (`status`,`created_at`,`id`),
  KEY `idx_workflow_effects_current_executor` (`current_executor_replica_id`),
  CONSTRAINT `fk_workflow_effects_continuation` FOREIGN KEY (`continuation_id`) REFERENCES `workflow_continuations` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_files`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_files` (
  `id` binary(16) NOT NULL,
  `scope` varchar(16) NOT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `owner_id` binary(16) DEFAULT NULL,
  `workflow_run_id` binary(16) DEFAULT NULL,
  `path` text NOT NULL,
  `name` text NOT NULL,
  `mime_type` text NOT NULL,
  `size_bytes` bigint(20) NOT NULL,
  `sha256` varchar(64) NOT NULL,
  `uri` text NOT NULL,
  `revision` bigint(20) NOT NULL DEFAULT 1,
  `is_current` tinyint(1) NOT NULL DEFAULT 1,
  `archived` tinyint(1) NOT NULL DEFAULT 0,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_workflow_files_library` (`scope`,`org_id`,`is_current`,`archived`),
  KEY `idx_workflow_files_run` (`workflow_run_id`,`id`),
  KEY `idx_workflow_files_archive` (`created_at`,`scope`,`workflow_run_id`,`id`),
  CONSTRAINT `fk_workflow_files_run` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_journal_entries`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_journal_entries` (
  `id` binary(16) NOT NULL,
  `version` bigint(20) NOT NULL,
  `workflow_run_id` binary(16) NOT NULL,
  `sequence` bigint(20) NOT NULL,
  `continuation_id` binary(16) DEFAULT NULL,
  `effect_id` binary(16) DEFAULT NULL,
  `entry_json` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_workflow_journal_entries_sequence` (`workflow_run_id`,`sequence`),
  KEY `idx_workflow_journal_entries_run` (`workflow_run_id`,`sequence`),
  KEY `idx_workflow_journal_entries_continuation` (`continuation_id`),
  KEY `idx_workflow_journal_entries_effect` (`effect_id`),
  CONSTRAINT `fk_workflow_journal_entries_continuation` FOREIGN KEY (`continuation_id`) REFERENCES `workflow_continuations` (`id`) ON DELETE SET NULL,
  CONSTRAINT `fk_workflow_journal_entries_effect` FOREIGN KEY (`effect_id`) REFERENCES `workflow_effects` (`id`) ON DELETE SET NULL,
  CONSTRAINT `fk_workflow_journal_entries_run` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_mutexes`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_mutexes` (
  `name` varchar(512) NOT NULL,
  `holder_run_id` binary(16) DEFAULT NULL,
  `holder_continuation_id` binary(16) DEFAULT NULL,
  `acquired_at` bigint(20) DEFAULT NULL,
  `hold_deadline` bigint(20) DEFAULT NULL,
  `overdue_at` bigint(20) DEFAULT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`name`),
  KEY `idx_workflow_mutexes_holder` (`holder_run_id`),
  KEY `idx_workflow_mutexes_archive` (`holder_run_id`,`updated_at`,`name`),
  CONSTRAINT `fk_workflow_mutex_holder` FOREIGN KEY (`holder_run_id`) REFERENCES `workflow_runs` (`id`) ON DELETE SET NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_revisions`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_revisions` (
  `id` binary(16) NOT NULL,
  `workflow_id` binary(16) NOT NULL,
  `revision` bigint(20) NOT NULL,
  `version` varchar(64) NOT NULL,
  `name` varchar(255) NOT NULL,
  `definition` longtext NOT NULL,
  `input_schema` longtext NOT NULL,
  `source` varchar(32) NOT NULL DEFAULT 'api',
  `actor_id` binary(16) DEFAULT NULL,
  `actor_kind` varchar(64) NOT NULL DEFAULT 'unknown',
  `note` text DEFAULT NULL,
  `created_at` bigint(20) NOT NULL,
  `digest` text NOT NULL DEFAULT '',
  `output_schema` longtext DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_workflow_revisions_seq` (`workflow_id`,`revision`),
  KEY `idx_workflow_revisions_created` (`workflow_id`,`created_at`),
  KEY `idx_workflow_revisions_archive` (`created_at`,`workflow_id`),
  CONSTRAINT `workflow_revisions_ibfk_1` FOREIGN KEY (`workflow_id`) REFERENCES `workflows` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_run_cursors`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_run_cursors` (
  `workflow_run_id` binary(16) NOT NULL,
  `cursor_id` binary(16) NOT NULL,
  `position` bigint(20) NOT NULL,
  `node_id` varchar(512) NOT NULL,
  `forked_by` text DEFAULT NULL,
  `suspended_by` binary(16) DEFAULT NULL,
  `suspended_seconds` bigint(20) NOT NULL DEFAULT 0,
  `last_output_json` text DEFAULT NULL,
  PRIMARY KEY (`workflow_run_id`,`cursor_id`),
  UNIQUE KEY `uq_workflow_run_cursors_position` (`workflow_run_id`,`position`),
  KEY `idx_workflow_run_cursors_node` (`workflow_run_id`,`node_id`),
  CONSTRAINT `workflow_run_cursors_ibfk_1` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_run_event_sources`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_run_event_sources` (
  `workflow_run_id` binary(16) NOT NULL,
  `node_id` varchar(512) NOT NULL,
  `pending_event_json` text DEFAULT NULL,
  PRIMARY KEY (`workflow_run_id`,`node_id`),
  CONSTRAINT `workflow_run_event_sources_ibfk_1` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_run_frames`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_run_frames` (
  `workflow_run_id` binary(16) NOT NULL,
  `frame_kind` varchar(64) NOT NULL,
  `frame_json` text NOT NULL,
  PRIMARY KEY (`workflow_run_id`,`frame_kind`),
  CONSTRAINT `workflow_run_frames_ibfk_1` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_run_pending_interrupts`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_run_pending_interrupts` (
  `workflow_run_id` binary(16) NOT NULL,
  `interrupt_id` binary(16) NOT NULL,
  `source` varchar(64) NOT NULL,
  `payload_json` text DEFAULT NULL,
  `cursor_id` binary(16) DEFAULT NULL,
  `requested_at` bigint(20) NOT NULL,
  PRIMARY KEY (`workflow_run_id`,`interrupt_id`),
  KEY `idx_workflow_run_pending_interrupts_target` (`workflow_run_id`,`cursor_id`,`requested_at`),
  CONSTRAINT `workflow_run_pending_interrupts_ibfk_1` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_runs`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_runs` (
  `id` binary(16) NOT NULL,
  `workflow_id` binary(16) NOT NULL,
  `workflow_snapshot` longtext DEFAULT NULL,
  `status` varchar(64) NOT NULL,
  `active_node_id` text DEFAULT NULL,
  `parameters` longtext NOT NULL,
  `watch_fired` tinyint(1) NOT NULL DEFAULT 0,
  `run_metadata_json` longtext DEFAULT NULL,
  `extra_json` longtext NOT NULL DEFAULT '{}',
  `created_at` bigint(20) NOT NULL,
  `started_at` bigint(20) DEFAULT NULL,
  `finished_at` bigint(20) DEFAULT NULL,
  `message` text DEFAULT NULL,
  `name` varchar(255) DEFAULT NULL,
  `scheduler_claimed_by` varchar(255) DEFAULT NULL,
  `scheduler_claimed_until` bigint(20) DEFAULT NULL,
  `orchestration_version` bigint(20) NOT NULL DEFAULT 0,
  `trigger_source_kind` text DEFAULT NULL,
  `trigger_actor_type` text DEFAULT NULL,
  `trigger_actor_replica_id` binary(16) DEFAULT NULL,
  `trigger_actor_display_name` text DEFAULT NULL,
  `trigger_request_host` text DEFAULT NULL,
  `trigger_request_ip` text DEFAULT NULL,
  `trigger_metadata` text NOT NULL DEFAULT '{}',
  `pipeline_run_id` binary(16) DEFAULT NULL,
  `correlation_key` varchar(255) DEFAULT NULL,
  `state_version` bigint(20) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_workflow_runs_status` (`status`),
  KEY `idx_workflow_runs_scheduler_claim` (`status`,`scheduler_claimed_until`),
  KEY `idx_workflow_runs_pipeline_run` (`pipeline_run_id`),
  KEY `idx_workflow_runs_correlation` (`workflow_id`,`correlation_key`),
  CONSTRAINT `workflow_runs_ibfk_1` FOREIGN KEY (`workflow_id`) REFERENCES `workflows` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_timer_interrupts`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_timer_interrupts` (
  `workflow_run_id` binary(16) NOT NULL,
  `timer_id` varchar(255) NOT NULL,
  `interval_seconds` bigint(20) NOT NULL,
  `next_due_at` bigint(20) NOT NULL,
  PRIMARY KEY (`workflow_run_id`,`timer_id`),
  KEY `idx_workflow_timer_interrupts_due` (`next_due_at`,`workflow_run_id`,`timer_id`),
  CONSTRAINT `fk_workflow_timer_interrupts_run` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`) ON DELETE CASCADE,
  CONSTRAINT `chk_workflow_timer_interrupt_interval` CHECK (`interval_seconds` > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_trigger_firings`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_trigger_firings` (
  `id` binary(16) NOT NULL,
  `trigger_id` binary(16) NOT NULL,
  `fire_key` varchar(255) NOT NULL,
  `workflow_run_id` binary(16) DEFAULT NULL,
  `scheduler_id` text NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `outcome` varchar(32) NOT NULL DEFAULT 'fired',
  PRIMARY KEY (`id`),
  UNIQUE KEY `trigger_id` (`trigger_id`,`fire_key`),
  KEY `workflow_run_id` (`workflow_run_id`),
  KEY `idx_workflow_trigger_firings_trigger` (`trigger_id`),
  KEY `idx_workflow_trigger_firings_archive` (`created_at`,`id`),
  CONSTRAINT `workflow_trigger_firings_ibfk_1` FOREIGN KEY (`trigger_id`) REFERENCES `workflow_triggers` (`id`) ON DELETE CASCADE,
  CONSTRAINT `workflow_trigger_firings_ibfk_2` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_triggers`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_triggers` (
  `id` binary(16) NOT NULL,
  `workflow_id` binary(16) NOT NULL,
  `kind` varchar(64) NOT NULL,
  `enabled` tinyint(1) NOT NULL,
  `configuration` longtext NOT NULL,
  `next_execution` bigint(20) DEFAULT NULL,
  `blackout_start` bigint(20) DEFAULT NULL,
  `blackout_end` bigint(20) DEFAULT NULL,
  `metadata` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_workflow_triggers_workflow` (`workflow_id`),
  KEY `idx_workflow_triggers_due` (`enabled`,`kind`,`next_execution`),
  CONSTRAINT `workflow_triggers_ibfk_1` FOREIGN KEY (`workflow_id`) REFERENCES `workflows` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflow_vm_modules`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflow_vm_modules` (
  `workflow_run_id` binary(16) NOT NULL,
  `version` bigint(20) NOT NULL,
  `module_json` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`workflow_run_id`),
  CONSTRAINT `fk_workflow_vm_modules_run` FOREIGN KEY (`workflow_run_id`) REFERENCES `workflow_runs` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workflows`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workflows` (
  `id` binary(16) NOT NULL,
  `name` varchar(255) NOT NULL,
  `version` text NOT NULL,
  `enabled` tinyint(1) NOT NULL,
  `input_schema` longtext NOT NULL,
  `definition` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `namespace` varchar(512) DEFAULT NULL,
  `org_id` binary(16) DEFAULT NULL,
  `resource_key` varchar(512) DEFAULT NULL,
  `output_schema` longtext DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_workflows_name` (`name`),
  KEY `idx_workflows_org` (`org_id`),
  KEY `idx_workflows_resource_key` (`resource_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_checkouts`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_checkouts` (
  `id` binary(16) NOT NULL,
  `workspace_id` binary(16) NOT NULL,
  `effect_id` binary(16) NOT NULL,
  `attempt` bigint(20) NOT NULL,
  `base_version` bigint(20) NOT NULL,
  `writer` bigint(20) NOT NULL,
  `fence` bigint(20) NOT NULL,
  `leased_until` bigint(20) NOT NULL,
  `checkout_json` longtext NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `workspace_id` (`workspace_id`,`effect_id`,`attempt`),
  KEY `idx_workspace_checkouts_lease` (`workspace_id`,`leased_until`),
  CONSTRAINT `workspace_checkouts_ibfk_1` FOREIGN KEY (`workspace_id`) REFERENCES `durable_workspaces` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_downloads`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_downloads` (
  `id` binary(16) NOT NULL,
  `workspace_id` binary(16) NOT NULL,
  `version` bigint(20) NOT NULL,
  `expires_at` bigint(20) NOT NULL,
  `download_json` longtext NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_workspace_downloads_expiry` (`workspace_id`,`version`,`expires_at`),
  CONSTRAINT `workspace_downloads_ibfk_1` FOREIGN KEY (`workspace_id`) REFERENCES `durable_workspaces` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_gc_objects`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_gc_objects` (
  `workspace_id` binary(16) NOT NULL,
  `fence` bigint(20) NOT NULL,
  `object_id` varchar(64) NOT NULL,
  `pack_id` varchar(128) NOT NULL,
  `location_json` longtext NOT NULL,
  PRIMARY KEY (`workspace_id`,`fence`,`object_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_gc_state`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_gc_state` (
  `workspace_id` binary(16) NOT NULL,
  `token` binary(16) NOT NULL,
  `fence` bigint(20) NOT NULL DEFAULT 0,
  `lease_until` bigint(20) NOT NULL DEFAULT 0,
  `last_revision` bigint(20) NOT NULL DEFAULT 0,
  PRIMARY KEY (`workspace_id`),
  CONSTRAINT `workspace_gc_state_ibfk_1` FOREIGN KEY (`workspace_id`) REFERENCES `durable_workspaces` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_leases`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_leases` (
  `id` binary(16) NOT NULL,
  `admission_id` binary(16) NOT NULL,
  `generation` bigint(20) NOT NULL,
  `scope` varchar(255) NOT NULL,
  `attempt` bigint(20) NOT NULL,
  `worker_instance_id` varchar(255) NOT NULL,
  `worker_replica_id` binary(16) DEFAULT NULL,
  `local_key` varchar(1024) NOT NULL,
  `requirements` longtext NOT NULL,
  `status` varchar(32) NOT NULL,
  `version` bigint(20) NOT NULL,
  `leased_until` bigint(20) NOT NULL,
  `unavailable_since` bigint(20) DEFAULT NULL,
  `evidence` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `updated_at` bigint(20) NOT NULL,
  `abandonment_notified_at` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_workspace_attempt` (`admission_id`,`generation`,`scope`,`attempt`),
  KEY `idx_workspace_worker` (`worker_instance_id`,`status`),
  KEY `idx_workspace_expiry` (`status`,`leased_until`),
  KEY `idx_workspace_abandonment_delivery` (`status`,`abandonment_notified_at`,`updated_at`),
  KEY `idx_workspace_leases_archive` (`status`,`created_at`,`admission_id`,`id`),
  CONSTRAINT `fk_workspace_admission` FOREIGN KEY (`admission_id`) REFERENCES `ingress_admissions` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_objects`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_objects` (
  `workspace_id` binary(16) NOT NULL,
  `object_id` varchar(64) NOT NULL,
  `pack_id` varchar(128) NOT NULL,
  `location_json` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  PRIMARY KEY (`workspace_id`,`object_id`),
  KEY `idx_workspace_objects_pack` (`workspace_id`,`pack_id`),
  CONSTRAINT `workspace_objects_ibfk_1` FOREIGN KEY (`workspace_id`) REFERENCES `durable_workspaces` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_pins`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_pins` (
  `workspace_id` binary(16) NOT NULL,
  `version` bigint(20) NOT NULL,
  `workflow_run_id` binary(16) NOT NULL,
  PRIMARY KEY (`workspace_id`,`version`,`workflow_run_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_readers`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_readers` (
  `id` binary(16) NOT NULL,
  `workspace_id` binary(16) NOT NULL,
  `version` bigint(20) NOT NULL,
  `lease_until` bigint(20) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_workspace_readers_lease` (`workspace_id`,`lease_until`),
  CONSTRAINT `workspace_readers_ibfk_1` FOREIGN KEY (`workspace_id`) REFERENCES `durable_workspaces` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_receipts`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_receipts` (
  `id` binary(16) NOT NULL,
  `workspace_id` binary(16) NOT NULL,
  `checkout_id` binary(16) NOT NULL,
  `fence` bigint(20) NOT NULL,
  `receipt_json` longtext NOT NULL,
  `created_at` bigint(20) NOT NULL,
  `consumed` bigint(20) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_workspace_receipts_checkout` (`checkout_id`,`consumed`),
  KEY `idx_workspace_receipts_workspace` (`workspace_id`),
  CONSTRAINT `workspace_receipts_ibfk_1` FOREIGN KEY (`workspace_id`) REFERENCES `durable_workspaces` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_retired_packs`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_retired_packs` (
  `workspace_id` binary(16) NOT NULL,
  `pack_id` varchar(128) NOT NULL,
  `delete_after` bigint(20) NOT NULL,
  PRIMARY KEY (`workspace_id`,`pack_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_snapshots`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_snapshots` (
  `workflow_run_id` binary(16) DEFAULT NULL,
  `workspace_id` binary(16) NOT NULL,
  `version` bigint(20) NOT NULL,
  `effect_id` binary(16) DEFAULT NULL,
  `attempt` bigint(20) DEFAULT NULL,
  `revision_id` varchar(512) NOT NULL,
  `snapshot_json` longtext NOT NULL,
  `deleted_at` bigint(20) DEFAULT NULL,
  PRIMARY KEY (`workspace_id`,`version`),
  UNIQUE KEY `workspace_id` (`workspace_id`,`effect_id`,`attempt`),
  KEY `idx_workspace_snapshot_uri` (`revision_id`),
  KEY `idx_workspace_snapshot_run` (`workspace_id`,`workflow_run_id`,`version`),
  CONSTRAINT `workspace_snapshots_ibfk_1` FOREIGN KEY (`workspace_id`) REFERENCES `durable_workspaces` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
DROP TABLE IF EXISTS `workspace_transfers`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!40101 SET character_set_client = utf8mb4 */;
CREATE TABLE `workspace_transfers` (
  `id` binary(16) NOT NULL,
  `workspace_id` binary(16) NOT NULL,
  `version` bigint(20) NOT NULL,
  `importing` bigint(20) NOT NULL,
  `state` varchar(20) NOT NULL,
  `token` binary(16) NOT NULL,
  `lease_until` bigint(20) NOT NULL DEFAULT 0,
  `progress` bigint(20) NOT NULL DEFAULT 0,
  `archive_uri` longtext DEFAULT NULL,
  `error` longtext DEFAULT NULL,
  `expires_at` bigint(20) NOT NULL,
  `job_json` longtext NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_workspace_transfers_pending` (`state`,`lease_until`),
  KEY `idx_workspace_transfers_roots` (`workspace_id`,`version`,`expires_at`),
  CONSTRAINT `workspace_transfers_ibfk_1` FOREIGN KEY (`workspace_id`) REFERENCES `durable_workspaces` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
/*!40103 SET TIME_ZONE=@OLD_TIME_ZONE */;

/*!40101 SET SQL_MODE=@OLD_SQL_MODE */;
/*!40014 SET FOREIGN_KEY_CHECKS=@OLD_FOREIGN_KEY_CHECKS */;
/*!40014 SET UNIQUE_CHECKS=@OLD_UNIQUE_CHECKS */;
/*!40101 SET CHARACTER_SET_CLIENT=@OLD_CHARACTER_SET_CLIENT */;
/*!40101 SET CHARACTER_SET_RESULTS=@OLD_CHARACTER_SET_RESULTS */;
/*!40101 SET COLLATION_CONNECTION=@OLD_COLLATION_CONNECTION */;
/*M!100616 SET NOTE_VERBOSITY=@OLD_NOTE_VERBOSITY */;
