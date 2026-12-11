//! Compatibility library for the built-in EOS nodes.
//!
//! The runtime loader and existing installations resolve `libaether_runtime.so`.
//! Built-in node implementations live in `aether-node` while this library keeps
//! the installed ABI and filename stable.
use eos_builtin_nodes::Api;

#[no_mangle]
pub extern "C" fn isos_node_v1() -> *const Api {
  eos_builtin_nodes::api()
}
