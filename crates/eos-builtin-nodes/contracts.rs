//! EOS facade for the shared canonical payload inventory.
pub use eos_node_interface::contracts::{all_data_types, data_type, data_types, datatype};

pub const COMMAND_TYPE: &str = "robot_command@v0.2";
pub const RECEIPT_TYPE: &str = "command_receipt@v0.2";
pub const STEP_TYPE: &str = "robot_step@v0.1";
pub const STEP_RECEIPT_TYPE: &str = "robot_step_receipt@v0.1";

pub(crate) fn command_port(id: &str, transport: &str) -> eos_node_interface::PortOptions {
  eos_node_interface::PortOptions {
    transport: transport.into(),
    contract: Some(eos_node_interface::PortContract {
      owner: "eos".into(),
      id: id.into(),
      version: id
        .rsplit_once("@v")
        .expect("versioned command type")
        .1
        .into(),
    }),
    ..Default::default()
  }
}

pub(crate) fn command_datatype(id: &str) -> eos_node_interface::Datatype {
  eos_node_interface::Datatype::from_shared_descriptor(
    all_data_types()
      .into_iter()
      .find(|value| value["id"] == id)
      .expect("command datatype"),
  )
  .expect("canonical command descriptor")
}
