//! Shared foundation diagnostics for the EOS owner and health worker.
use std::io;

pub fn append_with_run(
  level: &str,
  source: &str,
  message: &str,
  run_id: Option<&str>,
) -> io::Result<()> {
  let dir = eos_foundation::diagnostics::directory()?;
  if !dir.is_absolute() {
    return Err(io::Error::new(
      io::ErrorKind::InvalidInput,
      "EOS diagnostic directory must be absolute",
    ));
  }
  eos_foundation::diagnostics::write(
    &dir,
    source.strip_prefix("eos.").unwrap_or(source),
    level,
    "eos_event",
    message,
    run_id,
  )
}
