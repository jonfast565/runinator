//! UI-facing metadata catalogs for workflow node kinds, edges, and triggers.
//!
//! the command center renders the node palette, the step editor, the read-only detail view,
//! the edge palette, and trigger forms generically from these descriptors instead of
//! hardcoding each kind. this mirrors the provider metadata pattern (`providers::ProviderMetadata`):
//! the backend owns the contract and publishes it as data, so adding a node/edge/trigger kind is a
//! backend-only change. reuse `ParameterMetadata`/`RuninatorType` for every field schema.

use serde::{Deserialize, Serialize};

use crate::providers::ParameterMetadata;
use crate::value::Value;
use crate::workflows::{WorkflowNodeKind, WorkflowTriggerKind};

mod location_base;
pub use self::location_base::LocationBase;

mod edge_taxonomy;
pub use self::edge_taxonomy::EdgeTaxonomy;

mod field_location;
pub use field_location::FieldLocation;

mod ui_field;
pub use ui_field::UiField;

mod node_field_metadata;
pub use node_field_metadata::NodeFieldMetadata;

mod node_edge_slot;
pub use node_edge_slot::NodeEdgeSlot;

mod workflow_node_kind_metadata;
pub use workflow_node_kind_metadata::WorkflowNodeKindMetadata;

mod workflow_trigger_kind_metadata;
pub use workflow_trigger_kind_metadata::WorkflowTriggerKindMetadata;

mod enum_option_metadata;
pub use enum_option_metadata::EnumOptionMetadata;

mod enum_catalog_metadata;
pub use enum_catalog_metadata::EnumCatalogMetadata;
