use super::*;

pub(crate) fn daemon(
  paths: &config::Paths,
  deployment: &str,
  listener: UnixListener,
  owners: SharedOwners,
) -> Result<()> {
  // A manager session boundary is explicit; one-shot CLI reads must not
  // silently rotate the pre-run scope between commands.
  log_store::LogStore::new(paths, deployment)?.begin_manager_session()?;
  let _owner_logs = crate::runtime::owners::owner_services::OwnerLogPump::start(paths, deployment)?;
  let mut service_manager = services::ServiceManager::new(paths, deployment)?;
  let intake = super::socket::RequestIntake::start(listener)?;
  if !INTERRUPTED.load(Ordering::SeqCst)
    && let Ok(mut services) = owners.lock()
  {
    services.start_initial(deployment);
  }
  println!("IsOS API listening on {}", paths.socket().display());
  while !INTERRUPTED.load(Ordering::SeqCst) {
    if let Ok(mut services) = owners.try_lock() {
      services.poll();
    }
    if let Err(error) = service_manager.poll() {
      tracing::error!(
        event_code = "service_supervisor_failed",
        "service supervisor: {error:#}"
      );
      eprintln!("service supervisor: {error:#}");
    }
    if let Some((stream, line)) = intake.next()
      && let Err(error) = handle_client(paths, &mut service_manager, &owners, stream, &line)
    {
      tracing::warn!(
        event_code = "manager_client_failed",
        "API client: {error:#}"
      );
      eprintln!("API client: {error}");
    }
    std::thread::sleep(Duration::from_millis(10));
  }
  owner_deployment::cancel_all_startups_and_wait()?;
  service_manager.stop_all();
  tracing::info!(event_code = "manager_stopped", "IsOS manager stopped");
  fs::remove_file(paths.socket())?;
  Ok(())
}
