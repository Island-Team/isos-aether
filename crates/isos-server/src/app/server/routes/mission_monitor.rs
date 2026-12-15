//! Scoped, read-only Mission monitor for the deployment served by this manager.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MissionQuery {
  revision: Option<String>,
  run_id: Option<String>,
  dispatch_id: Option<String>,
  runs_before: Option<u64>,
  tasks_before: Option<u64>,
  history_before: Option<u64>,
  sequence: Option<u64>,
}

impl MissionQuery {
  fn filters(self) -> Result<Vec<(&'static str, String)>> {
    let mut filters = Vec::new();
    if let Some(value) = self.revision {
      anyhow::ensure!(
        value.len() == 64
          && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
        "invalid revision"
      );
      filters.push(("--revision", value));
    }
    for (name, value) in [
      ("--run-id", self.run_id),
      ("--dispatch-id", self.dispatch_id),
    ] {
      if let Some(value) = value {
        anyhow::ensure!(
          (1..=128).contains(&value.len())
            && value
              .bytes()
              .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte)),
          "invalid Mission record identifier"
        );
        filters.push((name, value));
      }
    }
    for (name, cursor) in [
      ("--runs-before", self.runs_before),
      ("--tasks-before", self.tasks_before),
      ("--history-before", self.history_before),
      ("--sequence", self.sequence),
    ] {
      if let Some(cursor) = cursor {
        anyhow::ensure!(
          (1..=(1 << 53) - 1).contains(&cursor),
          "invalid Mission cursor"
        );
        filters.push((name, cursor.to_string()));
      }
    }
    Ok(filters)
  }
}

pub(crate) async fn snapshot(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<MissionQuery>,
) -> ApiResult {
  authorized(&app, &headers)?;
  let filters = query
    .filters()
    .map_err(|error| err(StatusCode::BAD_REQUEST, error))?;
  static READERS: OnceLock<Arc<Semaphore>> = OnceLock::new();
  let permit = READERS
    .get_or_init(|| Arc::new(Semaphore::new(2)))
    .clone()
    .try_acquire_owned()
    .map_err(|_| err(StatusCode::SERVICE_UNAVAILABLE, "Mission monitor is busy"))?;
  let result = tokio::task::spawn_blocking(move || {
    let _permit = permit;
    crate::runtime::owners::mission_monitor::read(&app.paths, &app.deployment, filters)
  })
  .await;
  match result {
    Ok(Ok(snapshot)) => ok(snapshot),
    _ => Err(fail(
      StatusCode::SERVICE_UNAVAILABLE,
      "mission_monitor_unavailable",
      "Could not read EI Mission history",
      Value::Null,
    )),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn query() -> MissionQuery {
    MissionQuery {
      revision: None,
      run_id: Some("run-a".into()),
      dispatch_id: Some("dispatch-a".into()),
      runs_before: None,
      tasks_before: Some(5),
      history_before: Some(3),
      sequence: Some(6),
    }
  }

  #[test]
  fn mission_filters_reject_path_option_and_cursor_substitution() {
    assert_eq!(query().filters().unwrap().len(), 5);
    for value in ["../other-deployment", "--config=/tmp/malicious", ""] {
      let mut query = query();
      query.dispatch_id = Some(value.into());
      assert!(query.filters().is_err());
    }
    let mut invalid = query();
    invalid.history_before = Some(1 << 53);
    assert!(invalid.filters().is_err());
    let mut invalid = query();
    invalid.revision = Some("F".repeat(64));
    assert!(invalid.filters().is_err());
  }
}
