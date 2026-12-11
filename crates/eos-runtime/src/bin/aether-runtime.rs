//! Compatibility entry point for the EOS worker.
fn main() -> Result<(), Box<dyn std::error::Error>> {
  eos_owner::worker::main()
}
