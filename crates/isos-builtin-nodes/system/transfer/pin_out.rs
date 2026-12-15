//! Output-side passage pin on the consuming plane.

use isos_node_interface::{CompiledNode, Result};

pub fn compiled() -> Result<CompiledNode> {
  super::pin(
    "isos.system.transfer.pin_out@v0.2",
    "output",
    "Show the output end of a cross-plane passage. Workbench takes its datatype from the bound wire.",
  )
}
