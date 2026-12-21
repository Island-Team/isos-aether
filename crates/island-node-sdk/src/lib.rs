//! Resource-free node declarations and an explicit local host.
//!
//! JSON payloads are bounded control values. Bulk data stays in EOS pools; a
//! payload may carry an admitted pool reference, but this SDK does not lease or
//! copy pool storage. Owner composition retains pool and Dispatcher authority.
#[cfg(test)]
#[path = "../contract_data.rs"]
mod contract_data;
pub mod contracts;
pub mod package_check;
pub mod private_settings;
mod datatype;
mod registration;
pub use datatype::{
  CompletionCheck, command_metadata, CommandMetadata, DataTypeDescriptor, DataTypeOrigin,
  DataTypeRegistry, compiled_data_schema, valid_data_type_identity, validate_data_type_descriptor,
  validate_data_payload, validate_and_encode_data_payload,
};
mod definition;
mod models;
pub use models::JsonType;
#[doc(hidden)]
pub use serde as __serde;
#[doc(hidden)]
pub use serde_json as __serde_json;
mod endpoint;
pub use endpoint::{
  declared_operations, project_port_types, validate_endpoints, EndpointDescriptor, EndpointContext,
  EndpointRole, EndpointTask, EndpointReceipt,
};
mod runtime;
mod export;

pub use definition::{
  deferred_input_capability, CompiledNode, Datatype, DeliveryMode, Node, Payload, PoolAccess, PoolRequirement, Port,
  PortOptions, PortContract, Owner, Registry, Settings, Setup,
};
pub use runtime::{
  Dispatch, Emit, Host, Inbox, NodeLogLevel, NodeLogRecord, NodeLogSink, Publisher, Router, Runtime,
};
pub use export::{export, export_for};

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct SdkError(pub String);

pub type Result<T> = std::result::Result<T, SdkError>;

impl From<serde_json::Error> for SdkError {
  fn from(value: serde_json::Error) -> Self {
    Self(value.to_string())
  }
}

impl From<std::io::Error> for SdkError {
  fn from(value: std::io::Error) -> Self {
    Self(value.to_string())
  }
}
