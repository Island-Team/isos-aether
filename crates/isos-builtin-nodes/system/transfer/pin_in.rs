//! Input-side passage pin on the producing plane.

use isos_node_interface::{CompiledNode, Result};

pub fn compiled() -> Result<CompiledNode> {
  super::pin(
    "isos.system.transfer.pin_in@v0.2",
    "input",
    "Show the input end of a cross-plane passage. Workbench takes its datatype from the bound wire.",
  )
}
