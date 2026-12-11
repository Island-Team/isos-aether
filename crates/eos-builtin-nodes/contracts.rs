//! EOS facade for the shared canonical payload inventory.
pub use eos_node_interface::contracts::{all_data_types, data_type, data_types};

pub const LEGACY_COMMAND: &str = "robot_command@v0.1";
pub const EVENT_COMMAND: &str = "robot_command@v0.2";
pub const LEGACY_RECEIPT: &str = "command_receipt@v0.1";
pub const EVENT_RECEIPT: &str = "command_receipt@v0.2";

#[derive(Clone, Copy)]
pub enum CommandWire {
  Legacy,
  Event,
}

impl CommandWire {
  pub fn from_receipt(datatype: &str) -> Option<Self> {
    match datatype {
      LEGACY_RECEIPT => Some(Self::Legacy),
      EVENT_RECEIPT => Some(Self::Event),
      _ => None,
    }
  }

  pub const fn command(self) -> &'static str {
    match self {
      Self::Legacy => LEGACY_COMMAND,
      Self::Event => EVENT_COMMAND,
    }
  }

  pub const fn receipt(self) -> &'static str {
    match self {
      Self::Legacy => LEGACY_RECEIPT,
      Self::Event => EVENT_RECEIPT,
    }
  }

  pub const fn id_field(self) -> &'static str {
    match self {
      Self::Legacy => "command_id",
      Self::Event => "event_id",
    }
  }

  pub const fn version(self) -> &'static str {
    match self {
      Self::Legacy => "0.1",
      Self::Event => "0.2",
    }
  }

  pub fn port(self, id: &str, transport: &str) -> eos_node_interface::PortOptions {
    eos_node_interface::PortOptions {
      transport: transport.into(),
      contract: Some(eos_node_interface::PortContract {
        owner: "eos".into(),
        id: id.into(),
        version: self.version().into(),
      }),
      ..Default::default()
    }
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
