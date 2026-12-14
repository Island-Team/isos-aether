//! Named graph drafts. Pool entries never change the active deployment.
use super::*;
use std::path::Path;

const MAX_GRAPH_BYTES: usize = 1024 * 1024;
const MAX_GRAPHS: usize = 128;

fn editable_shape(graph: &Value) -> bool {
  graph_contract::to_saved_internal(graph).is_ok()
}

#[derive(Deserialize)]
pub(crate) struct PoolEdit {
  schema_version: Value,
  revision: String,
  graph: Value,
}

fn pool_path(app: &App, name: &str) -> ApiResultPath {
  process::validate_deployment_name(name)
    .map_err(|_| err(StatusCode::BAD_REQUEST, "invalid graph pool name"))?;
  Ok(
    app
      .paths
      .config
      .join("graph-pool")
      .join(format!("{name}.nodes.json")),
  )
}

type ApiResultPath = std::result::Result<PathBuf, (StatusCode, Json<Value>)>;

fn checked_pool_dir(path: &Path) -> ApiResultPath {
  match fs::symlink_metadata(path) {
    Ok(metadata) if metadata.file_type().is_dir() => Ok(path.to_path_buf()),
    Ok(_) => Err(err(
      StatusCode::UNPROCESSABLE_ENTITY,
      "graph pool directory is unsafe",
    )),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(path.to_path_buf()),
    Err(error) => Err(internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error)),
  }
}

fn read_entry(path: &Path) -> std::result::Result<Option<Vec<u8>>, (StatusCode, Json<Value>)> {
  match fs::symlink_metadata(path) {
    Ok(metadata) if !metadata.file_type().is_file() => Err(err(
      StatusCode::UNPROCESSABLE_ENTITY,
      "graph pool entry is unsafe",
    )),
    Ok(_) => fs::read(path)
      .map(Some)
      .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error)),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
    Err(error) => Err(internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error)),
  }
}

pub(crate) async fn list(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult {
  authorized(&app, &headers)?;
  graph::graph_work(move || {
    let dir = checked_pool_dir(&app.paths.config.join("graph-pool"))?;
    let mut graphs = Vec::new();
    if dir.exists() {
      for entry in fs::read_dir(dir).map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))? {
        let entry = entry.map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
        let filename = entry.file_name().to_string_lossy().into_owned();
        let Some(name) = filename.strip_suffix(".nodes.json") else { continue };
        if process::validate_deployment_name(name).is_err() { continue; }
        let bytes = read_entry(&entry.path())?.ok_or_else(|| err(StatusCode::NOT_FOUND, "graph pool entry disappeared"))?;
        if bytes.len() > MAX_GRAPH_BYTES { return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "graph pool entry is too large")); }
        let graph: Value = serde_json::from_slice(&bytes)
          .map_err(|_| err(StatusCode::UNPROCESSABLE_ENTITY, "graph pool entry is invalid"))?;
        if !editable_shape(&graph) { continue; }
        graphs.push(json!({"name":name,"revision":graph_contract::revision(&bytes),"version":graph["version"]}));
        if graphs.len() > MAX_GRAPHS { return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "graph pool is full")); }
      }
    }
    graphs.sort_by(|a,b| a["name"].as_str().cmp(&b["name"].as_str()));
    ok(json!({"graphs":graphs}))
  }).await
}

pub(crate) async fn get(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  UrlPath(name): UrlPath<String>,
) -> ApiResult {
  authorized(&app, &headers)?;
  graph::graph_work(move || {
    let path = pool_path(&app, &name)?;
    checked_pool_dir(path.parent().expect("pool path has parent"))?;
    let bytes =
      read_entry(&path)?.ok_or_else(|| err(StatusCode::NOT_FOUND, "graph pool entry not found"))?;
    if bytes.len() > MAX_GRAPH_BYTES {
      return Err(err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "graph pool entry is too large",
      ));
    }
    let graph: Value = serde_json::from_slice(&bytes).map_err(|_| {
      err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "graph pool entry is invalid",
      )
    })?;
    if !editable_shape(&graph) {
      return Err(err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "unsupported saved graph format",
      ));
    }
    ok(json!({"name":name,"revision":graph_contract::revision(&bytes),"graph":graph}))
  })
  .await
}

pub(crate) async fn put(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  UrlPath(name): UrlPath<String>,
  Json(mut edit): Json<PoolEdit>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if edit.schema_version != "0.1.0" {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "unsupported API schema version",
    ));
  }
  graph::graph_work(move || {
    let path = pool_path(&app, &name)?;
    checked_pool_dir(path.parent().expect("pool path has parent"))?;
    if graph_contract::is_saved(&edit.graph) {
      crate::domain::graph::requirements::refresh(&mut edit.graph)
        .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?;
    }
    if graph_contract::is_saved(&edit.graph) {
      crate::domain::graph::hardware_bindings::complete_saved_draft(&mut edit.graph)
        .map_err(|error| err(StatusCode::UNPROCESSABLE_ENTITY, &error.message))?;
    }
    if !editable_shape(&edit.graph) {
      return Err(err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "graph pool requires an editable 0.2.2 graph",
      ));
    }
    let bytes = serde_json::to_vec_pretty(&edit.graph)
      .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?;
    if bytes.len() > MAX_GRAPH_BYTES {
      return Err(err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "graph pool entry is too large",
      ));
    }
    let _lock = crate::runtime::lock::Lock::take(&app.paths)
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
    let prior = read_entry(&path)?;
    let current = prior
      .as_deref()
      .map(graph_contract::revision)
      .unwrap_or_default();
    if current != edit.revision {
      return Err(err(StatusCode::CONFLICT, "graph pool revision changed"));
    }
    if prior.is_none() {
      let count = fs::read_dir(path.parent().expect("pool path has parent"))
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".nodes.json"))
        .count();
      if count >= MAX_GRAPHS {
        return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "graph pool is full"));
      }
    }
    crate::app::config::atomic_write(&path, &bytes)
      .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
    ok(json!({"name":name,"revision":graph_contract::revision(&bytes),"graph":edit.graph}))
  })
  .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LayoutEdit {
  schema_version: String,
  revision: String,
  layout: Value,
}

const MAX_LAYOUT_BYTES: usize = 256 * 1024;

fn layout_path(app: &App, name: &str) -> ApiResultPath {
  let graph = pool_path(app, name)?;
  checked_pool_dir(graph.parent().expect("pool path has parent"))?;
  read_entry(&graph)?.ok_or_else(|| err(StatusCode::NOT_FOUND, "graph pool entry not found"))?;
  Ok(graph.with_file_name(format!("web-ui-{name}.json")))
}

fn layout_id(value: &str) -> bool {
  let mut bytes = value.bytes();
  value.len() <= 48
    && bytes.next().is_some_and(|byte| byte.is_ascii_lowercase())
    && bytes
      .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-'))
}

fn validate_layout(layout: &Value) -> std::result::Result<(), (StatusCode, Json<Value>)> {
  let invalid = || err(StatusCode::UNPROCESSABLE_ENTITY, "invalid graph layout");
  let root = layout.as_object().ok_or_else(invalid)?;
  if root.keys().any(|key| {
    !matches!(
      key.as_str(),
      "schema_version" | "positions" | "mirrors" | "planes" | "custom_planes"
    )
  }) || layout["schema_version"] != "0.1.0"
  {
    return Err(invalid());
  }
  let positions = layout["positions"].as_object().ok_or_else(invalid)?;
  let mirrors = layout["mirrors"].as_object().ok_or_else(invalid)?;
  let planes = root
    .get("planes")
    .map(|value| value.as_object().ok_or_else(invalid))
    .transpose()?;
  let custom = root
    .get("custom_planes")
    .map(|value| value.as_array().ok_or_else(invalid))
    .transpose()?;
  let mut declared = std::collections::BTreeSet::from(["main", "memory", "pool"]);
  for value in custom.into_iter().flatten() {
    let id = value
      .as_str()
      .filter(|id| layout_id(id))
      .ok_or_else(invalid)?;
    if !declared.insert(id) || declared.len() > 128 {
      return Err(invalid());
    }
  }
  if positions.len() > 2048
    || mirrors.len() > 2048
    || planes.is_some_and(|planes| {
      planes.len() > 2048
        || planes.values().any(|plane| {
          plane
            .as_str()
            .is_none_or(|id| id == "main" || !declared.contains(id))
        })
    })
  {
    return Err(invalid());
  }
  for path in positions
    .keys()
    .chain(mirrors.keys())
    .chain(planes.into_iter().flat_map(|map| map.keys()))
  {
    let parts: Vec<_> = path.split('/').collect();
    let valid = match parts.first().copied() {
      Some("isos" | "ei") => parts.len() == 4,
      Some("eos") => parts.len() == 5,
      _ => false,
    };
    if !valid
      || path.len() > 512
      || parts
        .iter()
        .any(|part| part.is_empty() || *part == "." || *part == "..")
    {
      return Err(invalid());
    }
  }
  for point in positions.values() {
    if point.as_object().is_none_or(|point| point.len() != 2)
      || ["x", "y"].iter().any(|axis| {
        point[*axis]
          .as_f64()
          .is_none_or(|value| !value.is_finite() || value.abs() > 1_000_000.0)
      })
    {
      return Err(invalid());
    }
  }
  if mirrors.values().any(|value| !value.is_boolean()) {
    return Err(invalid());
  }
  Ok(())
}

pub(crate) async fn get_layout(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  UrlPath(name): UrlPath<String>,
) -> ApiResult {
  authorized(&app, &headers)?;
  graph::graph_work(move || {
    let path = layout_path(&app, &name)?;
    let bytes = read_entry(&path)?;
    if bytes
      .as_ref()
      .is_some_and(|bytes| bytes.len() > MAX_LAYOUT_BYTES)
    {
      return Err(err(
        StatusCode::UNPROCESSABLE_ENTITY,
        "graph layout is too large",
      ));
    }
    let revision = bytes
      .as_deref()
      .map(graph_contract::revision)
      .unwrap_or_default();
    let layout: Value = match bytes {
      Some(bytes) => serde_json::from_slice(&bytes)
        .map_err(|_| err(StatusCode::UNPROCESSABLE_ENTITY, "invalid graph layout"))?,
      None => json!({"schema_version":"0.1.0","positions":{},"mirrors":{}}),
    };
    validate_layout(&layout)?;
    ok(json!({"revision":revision,"layout":layout}))
  })
  .await
}

pub(crate) async fn put_layout(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  UrlPath(name): UrlPath<String>,
  Json(edit): Json<LayoutEdit>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if edit.schema_version != "0.1.0" {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "unsupported API schema version",
    ));
  }
  validate_layout(&edit.layout)?;
  let bytes = serde_json::to_vec_pretty(&edit.layout)
    .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?;
  if bytes.len() > MAX_LAYOUT_BYTES {
    return Err(err(
      StatusCode::UNPROCESSABLE_ENTITY,
      "graph layout is too large",
    ));
  }
  graph::graph_work(move || {
    let _lock = crate::runtime::lock::Lock::take(&app.paths)
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
    let path = layout_path(&app, &name)?;
    let current = read_entry(&path)?
      .as_deref()
      .map(graph_contract::revision)
      .unwrap_or_default();
    if current != edit.revision {
      return Err(err(StatusCode::CONFLICT, "graph layout revision changed"));
    }
    crate::app::config::atomic_write(&path, &bytes)
      .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
    ok(json!({"revision":graph_contract::revision(&bytes),"layout":edit.layout}))
  })
  .await
}

#[cfg(test)]
mod tests {
  use super::*;

  fn layout_app() -> (tempfile::TempDir, Arc<App>) {
    let temp = tempfile::tempdir().unwrap();
    let paths = crate::app::config::Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    for name in ["demo", "other"] {
      crate::app::config::atomic_write(
        &paths.graph_pool_path(name),
        br#"{"version":"0.2.2","robot":{"id":"demo","name":"Demo"},"eos_instances":{},"nodes":{}}"#,
      )
      .unwrap();
    }
    (
      temp,
      Arc::new(App {
        paths,
        deployment: "default".into(),
      }),
    )
  }

  #[test]
  fn custom_planes_must_be_declared() {
    let mut layout = json!({
      "schema_version": "0.1.0", "positions": {}, "mirrors": {},
      "planes": {"eos/primary/hardware/arm/joint": "workcell"},
      "custom_planes": ["empty", "workcell"]
    });
    assert_eq!(layout["custom_planes"], json!(["empty", "workcell"]));
    assert!(validate_layout(&layout).is_ok());
    layout["planes"]["eos/primary/hardware/arm/joint"] = json!("undeclared");
    assert!(validate_layout(&layout).is_err());
  }

  #[tokio::test]
  async fn layouts_round_trip_per_file_without_changing_graph_and_reject_stale_writes() {
    let (_temp, app) = layout_app();
    let graph_bytes = fs::read(app.paths.graph_pool_path("demo")).unwrap();
    let initial = get_layout(State(app.clone()), HeaderMap::new(), UrlPath("demo".into()))
      .await
      .unwrap()
      .0;
    assert_eq!(initial["data"]["revision"], "");
    assert_eq!(initial["data"]["layout"]["positions"], json!({}));
    let layout = json!({"schema_version":"0.1.0","positions":{"ei/cognition/context/environment":{"x":-40.5,"y":812}},"mirrors":{"ei/cognition/context/environment":true},"planes":{"ei/cognition/context/environment":"memory"}});
    let saved = put_layout(
      State(app.clone()),
      HeaderMap::new(),
      UrlPath("demo".into()),
      Json(LayoutEdit {
        schema_version: "0.1.0".into(),
        revision: String::new(),
        layout: layout.clone(),
      }),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(saved["data"]["layout"], layout);
    let reloaded = get_layout(State(app.clone()), HeaderMap::new(), UrlPath("demo".into()))
      .await
      .unwrap()
      .0;
    assert_eq!(reloaded, saved);
    assert_eq!(
      fs::read(app.paths.graph_pool_path("demo")).unwrap(),
      graph_bytes
    );
    let other = get_layout(
      State(app.clone()),
      HeaderMap::new(),
      UrlPath("other".into()),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(other["data"]["layout"]["positions"], json!({}));
    let stale = put_layout(
      State(app.clone()),
      HeaderMap::new(),
      UrlPath("demo".into()),
      Json(LayoutEdit {
        schema_version: "0.1.0".into(),
        revision: String::new(),
        layout,
      }),
    )
    .await
    .unwrap_err();
    assert_eq!(stale.0, StatusCode::CONFLICT);
    assert_eq!(
      get_layout(State(app), HeaderMap::new(), UrlPath("demo".into()))
        .await
        .unwrap()
        .0,
      saved
    );
  }

  #[tokio::test]
  async fn demo_layout_reads_disk_changes_and_rejects_conflicts() {
    let (_temp, app) = layout_app();
    let path = app.paths.config.join("graph-pool/web-ui-demo.json");
    let mut layout = json!({"schema_version":"0.1.0","positions":{"ei/cognition/context/environment":{"x":321,"y":456}},"mirrors":{"ei/cognition/context/environment":true}});
    let bytes = serde_json::to_vec(&layout).unwrap();
    fs::write(&path, &bytes).unwrap();
    let initial = get_layout(State(app.clone()), HeaderMap::new(), UrlPath("demo".into()))
      .await
      .unwrap()
      .0;
    assert_eq!(initial["data"]["layout"], layout);
    assert_eq!(
      initial["data"]["revision"],
      graph_contract::revision(&bytes)
    );
    layout["positions"]["ei/cognition/context/environment"]["x"] = json!(654);
    fs::write(&path, serde_json::to_vec(&layout).unwrap()).unwrap();
    let reloaded = get_layout(State(app.clone()), HeaderMap::new(), UrlPath("demo".into()))
      .await
      .unwrap()
      .0;
    assert_eq!(reloaded["data"]["layout"], layout);
    assert_ne!(reloaded["data"]["revision"], initial["data"]["revision"]);
    assert_eq!(
      put_layout(
        State(app.clone()),
        HeaderMap::new(),
        UrlPath("demo".into()),
        Json(LayoutEdit {
          schema_version: "0.1.0".into(),
          revision: initial["data"]["revision"].as_str().unwrap().into(),
          layout,
        })
      )
      .await
      .unwrap_err()
      .0,
      StatusCode::CONFLICT
    );
    let conflict = b"<<<<<<< HEAD\n=======\n>>>>>>> branch";
    fs::write(&path, conflict).unwrap();
    assert_eq!(
      get_layout(State(app), HeaderMap::new(), UrlPath("demo".into()))
        .await
        .unwrap_err()
        .0,
      StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(fs::read(&path).unwrap(), conflict);
  }

  #[tokio::test]
  async fn layouts_reject_invalid_data_missing_graphs_and_unsafe_paths() {
    let (temp, app) = layout_app();
    for layout in [
      json!({"schema_version":"0.1.0","positions":{"bad":{"x":0,"y":0}},"mirrors":{}}),
      json!({"schema_version":"0.1.0","positions":{"ei/cognition/context/environment":{"x":1e9,"y":0}},"mirrors":{}}),
      json!({"schema_version":"0.1.0","positions":{},"mirrors":{"ei/cognition/context/environment":"yes"}}),
      json!({"schema_version":"0.1.0","positions":{},"mirrors":{},"planes":{"ei/cognition/context/environment":"main"}}),
      json!({"schema_version":"0.1.0","positions":{},"mirrors":{},"planes":{"bad":"pool"}}),
      json!({"schema_version":"9","positions":{},"mirrors":{}}),
    ] {
      assert_eq!(
        put_layout(
          State(app.clone()),
          HeaderMap::new(),
          UrlPath("demo".into()),
          Json(LayoutEdit {
            schema_version: "0.1.0".into(),
            revision: String::new(),
            layout
          })
        )
        .await
        .unwrap_err()
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
      );
    }
    for (name, status) in [
      ("missing", StatusCode::NOT_FOUND),
      ("../demo", StatusCode::BAD_REQUEST),
    ] {
      assert_eq!(
        get_layout(State(app.clone()), HeaderMap::new(), UrlPath(name.into()))
          .await
          .unwrap_err()
          .0,
        status
      );
    }
    let outside = temp.path().join("outside.json");
    fs::write(&outside, b"private").unwrap();
    std::os::unix::fs::symlink(
      &outside,
      app.paths.config.join("graph-pool/web-ui-demo.json"),
    )
    .unwrap();
    assert_eq!(
      get_layout(State(app.clone()), HeaderMap::new(), UrlPath("demo".into()))
        .await
        .unwrap_err()
        .0,
      StatusCode::UNPROCESSABLE_ENTITY
    );
    let rejected = put_layout(
      State(app),
      HeaderMap::new(),
      UrlPath("demo".into()),
      Json(LayoutEdit {
        schema_version: "0.1.0".into(),
        revision: String::new(),
        layout: json!({"schema_version":"0.1.0","positions":{},"mirrors":{}}),
      }),
    )
    .await
    .unwrap_err();
    assert_eq!(rejected.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(fs::read(outside).unwrap(), b"private");
  }

  #[tokio::test]
  async fn named_drafts_are_revision_fenced_and_do_not_change_active_graph() {
    let temp = tempfile::tempdir().unwrap();
    let paths = crate::app::config::Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let active = paths.node_graph_path("default");
    let active_bytes = br#"{"version":"0.2.1","robot":{"id":"active","name":"Active"},"cores":{"isos":{"layers":{}}}}"#;
    crate::app::config::atomic_write(&active, active_bytes).unwrap();
    let app = Arc::new(App {
      paths,
      deployment: "default".into(),
    });
    let mut graph = json!({"version":"0.2.2","robot":{"id":"robot","name":"Robot"},"eos_instances":{"primary":{}},"nodes":{}});
    // Saving portable requirements must not require a local package catalog.
    graph["nodes"]["ei/cognition/custom/example"] = json!({"node_type":"ei.cognition.custom.example@v0.2", "package":{"id":"vendor/uninstalled","version":"1.0.0"}});
    let mut expected_graph = graph.clone();
    crate::domain::graph::requirements::refresh(&mut expected_graph).unwrap();
    let saved = put(
      State(app.clone()),
      HeaderMap::new(),
      UrlPath("draft-a".into()),
      Json(PoolEdit {
        schema_version: json!("0.1.0"),
        revision: String::new(),
        graph: graph.clone(),
      }),
    )
    .await
    .unwrap()
    .0;
    let revision = saved["data"]["revision"].as_str().unwrap();
    assert_eq!(saved["data"]["graph"], expected_graph);
    let listed = list(State(app.clone()), HeaderMap::new()).await.unwrap().0;
    assert!(
      listed["data"]["graphs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["name"] == "draft-a")
    );
    let loaded = get(
      State(app.clone()),
      HeaderMap::new(),
      UrlPath("draft-a".into()),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(loaded["data"]["revision"], revision);
    assert_eq!(fs::read(active).unwrap(), active_bytes);
    let conflict = put(
      State(app),
      HeaderMap::new(),
      UrlPath("draft-a".into()),
      Json(PoolEdit {
        schema_version: json!("0.1.0"),
        revision: String::new(),
        graph,
      }),
    )
    .await
    .unwrap_err();
    assert_eq!(conflict.0, StatusCode::CONFLICT);
  }

  #[tokio::test]
  async fn invalid_shape_and_symlink_entry_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let paths = crate::app::config::Paths {
      config: temp.path().join("config"),
      data: temp.path().join("data"),
      runtime: temp.path().join("run"),
      qualification_projection: None,
    };
    paths.prepare().unwrap();
    let app = Arc::new(App {
      paths,
      deployment: "default".into(),
    });
    let rejected = put(
      State(app.clone()),
      HeaderMap::new(),
      UrlPath("bad".into()),
      Json(PoolEdit {
        schema_version: json!("0.1.0"),
        revision: String::new(),
        graph: json!({"version":"0.2.1"}),
      }),
    )
    .await
    .unwrap_err();
    assert_eq!(rejected.0, StatusCode::UNPROCESSABLE_ENTITY);
    let dir = app.paths.config.join("graph-pool");
    fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(temp.path().join("elsewhere"), dir.join("bad.nodes.json")).unwrap();
    let rejected = get(State(app), HeaderMap::new(), UrlPath("bad".into()))
      .await
      .unwrap_err();
    assert_eq!(rejected.0, StatusCode::UNPROCESSABLE_ENTITY);
  }
}
