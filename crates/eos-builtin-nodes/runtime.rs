//! Node-owned host requirements consumed by generic owner composition.
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Host {
  Demo,
  Dispatcher,
  Bridge,
  Pool,
  Inference,
  DirectOnly,
  Sdk,
}
#[derive(Clone, Copy, Debug)]
pub struct Binding {
  pub host: Host,
  pub mock_workspace: bool,
  pub observation_output: Option<&'static str>,
  pub dispatcher_part: bool,
  pub command_output: Option<&'static str>,
}
impl Binding {
  pub const fn new(host: Host) -> Self {
    Self {
      host,
      mock_workspace: false,
      observation_output: None,
      dispatcher_part: false,
      command_output: None,
    }
  }
}
include!(concat!(env!("OUT_DIR"), "/node_bindings.rs"));
static BINDINGS: LazyLock<BTreeMap<String, Binding>> = LazyLock::new(|| {
  let mut entries = BTreeMap::new();
  for (id, binding) in bindings() {
    assert!(
      entries.insert(id, binding).is_none(),
      "duplicate node host binding"
    );
  }
  entries
});
pub fn binding(type_id: &str) -> Option<Binding> {
  BINDINGS.get(type_id).copied().or_else(|| {
    crate::declarations::registry()
      .get(type_id)
      .filter(|node| node.executable())
      .map(|_| Binding::new(Host::Sdk))
  })
}
pub fn uses(type_id: &str, host: Host) -> bool {
  binding(type_id).is_some_and(|binding| binding.host == host)
}
