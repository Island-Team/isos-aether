//! Named graph drafts. Pool entries never change the active deployment.
use super::*;
use std::path::Path;

const MAX_GRAPH_BYTES: usize = 1024 * 1024;
const MAX_GRAPHS: usize = 128;

fn editable_shape(graph: &Value) -> bool {
  graph_contract::is_saved(graph)
    && graph["robot"].is_object()
    && graph["eos_instances"].is_object()
    && graph.get("cores").is_none()
    && graph.get("robots").is_none()
    && graph["nodes"].as_object().is_some_and(|nodes| {
      nodes.iter().all(|(path, node)| {
        crate::domain::graph::multi_eos::parts(path).is_some()
          && node["node_type"].is_string()
          && node.get("id").is_none()
      })
    })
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DraftEdit {
  schema_version: String,
  revision: String,
  graph: Value,
}

/// Persist the editor's exact draft without preparing an owner generation.
pub(crate) async fn put(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  UrlPath(name): UrlPath<String>,
  Json(edit): Json<DraftEdit>,
) -> ApiResult {
  authorized(&app, &headers)?;
  if edit.schema_version != "0.1.0" {
    return Err(err(
      StatusCode::BAD_REQUEST,
      "unsupported API schema version",
    ));
  }
  if !editable_shape(&edit.graph) {
    return Err(err(
      StatusCode::UNPROCESSABLE_ENTITY,
      "unsupported saved graph format",
    ));
  }
  graph::graph_work(move || {
    let path = pool_path(&app, &name)?;
    let _lock = crate::runtime::lock::Lock::take(&app.paths)
      .map_err(|error| internal_err(StatusCode::SERVICE_UNAVAILABLE, &error))?;
    let dir = checked_pool_dir(path.parent().expect("pool path has parent"))?;
    let previous = match graph_apply::read_pool(&app.paths, &name) {
      Ok(bytes) if bytes.len() > MAX_GRAPH_BYTES => {
        return Err(err(
          StatusCode::UNPROCESSABLE_ENTITY,
          "graph pool entry is too large",
        ));
      }
      Ok(bytes) => Some(bytes),
      Err(graph_apply::ApplyError::NotFound) => None,
      Err(error) => return Err(graph::apply_error(error)),
    };
    if previous
      .as_deref()
      .map(graph_contract::revision)
      .unwrap_or_default()
      != edit.revision
    {
      return Err(err(StatusCode::CONFLICT, "graph pool revision changed"));
    }
    if previous.is_none() && dir.exists() {
      let count = fs::read_dir(&dir)
        .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".nodes.json"))
        .count();
      if count >= MAX_GRAPHS {
        return Err(err(StatusCode::UNPROCESSABLE_ENTITY, "graph pool is full"));
      }
    }
    let bytes = if let Some(bytes) = previous
      .filter(|bytes| serde_json::from_slice::<Value>(bytes).is_ok_and(|saved| saved == edit.graph))
    {
      bytes
    } else {
      let bytes = serde_json::to_vec_pretty(&edit.graph)
        .map_err(|error| internal_err(StatusCode::UNPROCESSABLE_ENTITY, &error))?;
      if bytes.len() > MAX_GRAPH_BYTES {
        return Err(err(
          StatusCode::UNPROCESSABLE_ENTITY,
          "graph pool entry is too large",
        ));
      }
      crate::app::config::atomic_write(&path, &bytes)
        .map_err(|error| internal_err(StatusCode::INTERNAL_SERVER_ERROR, &error))?;
      bytes
    };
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
      "schema_version" | "positions" | "mirrors" | "planes" | "custom_planes" | "port_order"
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
  let valid_node_path = |path: &str| {
    let parts: Vec<_> = path.split('/').collect();
    let valid_scope = match parts.first().copied() {
      Some("isos" | "ei") => parts.len() == 4,
      Some("eos") => parts.len() == 5,
      _ => false,
    };
    valid_scope
      && path.len() <= 512
      && parts
        .iter()
        .all(|part| !part.is_empty() && *part != "." && *part != "..")
  };
  if let Some(order) = root.get("port_order") {
    let nodes = order.as_object().ok_or_else(invalid)?;
    if nodes.len() > 2048 {
      return Err(invalid());
    }
    for (path, sides) in nodes {
      if !valid_node_path(path) {
        return Err(invalid());
      }
      for (side, values) in sides.as_object().ok_or_else(invalid)? {
        if !matches!(side.as_str(), "input" | "output") {
          return Err(invalid());
        }
        let mut seen = std::collections::BTreeSet::new();
        for value in values.as_array().ok_or_else(invalid)? {
          let name = value.as_str().ok_or_else(invalid)?;
          if name.is_empty()
            || name.len() > 512
            || name.chars().any(char::is_control)
            || !seen.insert(name)
          {
            return Err(invalid());
          }
        }
      }
    }
  }
  let valid_projection = |key: &str| {
    key.len() <= 1536
      && !key.chars().any(char::is_control)
      && key
        .strip_prefix("passage:")
        .and_then(|id| id.split_once(':'))
        .is_some_and(|(plane, edge)| declared.contains(plane) && !edge.is_empty())
  };
  if positions
    .keys()
    .any(|key| !valid_node_path(key) && !valid_projection(key))
    || mirrors
      .keys()
      .chain(planes.into_iter().flat_map(|map| map.keys()))
      .any(|key| !valid_node_path(key))
  {
    return Err(invalid());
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
  fn accepts_port_order_and_rejects_duplicate_or_invalid_names() {
    let mut layout = json!({
      "schema_version":"0.1.0", "positions":{}, "mirrors":{},
      "port_order":{"ei/mission/plan/plan":{"input":["cell"],"output":["call:execution","current"]}}
    });
    assert!(validate_layout(&layout).is_ok());
    layout["port_order"]["ei/mission/plan/plan"]["output"] = json!(["current", "current"]);
    assert!(validate_layout(&layout).is_err());
    layout["port_order"]["ei/mission/plan/plan"] = json!({"left":["current"]});
    assert!(validate_layout(&layout).is_err());
  }

  #[tokio::test]
  async fn bundled_mujoco_layout_covers_the_demo_and_preserves_saved_geometry() {
    let (_temp, app) = layout_app();
    crate::domain::graph::starter::init(&app.paths, "default").unwrap();
    let name = "demo-mujoco";
    let layout = get_layout(State(app.clone()), HeaderMap::new(), UrlPath(name.into()))
      .await
      .unwrap()
      .0;
    let graph: Value =
      serde_json::from_slice(&fs::read(app.paths.graph_pool_path(name)).unwrap()).unwrap();
    assert!(
      graph["nodes"]
        .as_object()
        .unwrap()
        .keys()
        .all(|node| layout["data"]["layout"]["positions"].get(node).is_some())
    );
    let saved = json!({"schema_version":"0.1.0","positions":{},"mirrors":{}});
    let path = layout_path(&app, name).unwrap();
    fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
    crate::domain::graph::starter::init(&app.paths, "default").unwrap();
    let reloaded = get_layout(State(app), HeaderMap::new(), UrlPath(name.into()))
      .await
      .unwrap()
      .0;
    assert_eq!(reloaded["data"]["layout"], saved);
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
    let layout = json!({"schema_version":"0.1.0","positions":{"ei/cognition/context/environment":{"x":-40.5,"y":812},"passage:memory:sample":{"x":40,"y":60}},"mirrors":{"ei/cognition/context/environment":true},"planes":{"ei/cognition/context/environment":"memory"},"port_order":{"ei/cognition/context/environment":{"input":["snapshot","image"],"output":["request","current"]}}});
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
  async fn symlinked_graph_entry_rejects_reads() {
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
    let dir = app.paths.config.join("graph-pool");
    fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(temp.path().join("elsewhere"), dir.join("bad.nodes.json")).unwrap();
    let rejected = get(State(app), HeaderMap::new(), UrlPath("bad".into()))
      .await
      .unwrap_err();
    assert_eq!(rejected.0, StatusCode::UNPROCESSABLE_ENTITY);
  }
}

#[cfg(test)]
mod draft_tests {
  use super::*;

  #[tokio::test]
  async fn saved_invalid_draft_remains_editable_after_apply_rejects_it() {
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
    let draft = json!({
      "version":"0.2.2", "robot":{"id":"demo","name":"Draft"},
      "eos_instances":{},
      "nodes":{"eos/missing/hardware/mock/arm":{"node_type":"eos.hardware.mock.arm@v0.2"}}
    });
    let response = put(
      State(app.clone()),
      HeaderMap::new(),
      UrlPath("edited".into()),
      Json(DraftEdit {
        schema_version: "0.1.0".into(),
        revision: String::new(),
        graph: draft.clone(),
      }),
    )
    .await
    .unwrap()
    .0;
    let revision = response["data"]["revision"].as_str().unwrap();
    let apply = serde_json::from_value(
      json!({"schema_version":"0.1.0","pool_name":"edited","revision":revision,"graph":draft}),
    )
    .unwrap();
    let error = graph::apply_node_graph_inner(State(app.clone()), HeaderMap::new(), Json(apply))
      .await
      .unwrap_err();
    assert_eq!(error.0, StatusCode::UNPROCESSABLE_ENTITY);
    let read = get(
      State(app.clone()),
      HeaderMap::new(),
      UrlPath("edited".into()),
    )
    .await
    .unwrap()
    .0;
    assert_eq!(read["data"], response["data"]);
    let pools = list(State(app.clone()), HeaderMap::new()).await.unwrap().0;
    assert_eq!(pools["data"]["graphs"][0]["name"], "edited");
    assert_eq!(app.paths.bound_graph_name("default"), "demo");
    let stale = put(
      State(app),
      HeaderMap::new(),
      UrlPath("edited".into()),
      Json(DraftEdit {
        schema_version: "0.1.0".into(),
        revision: String::new(),
        graph: draft,
      }),
    )
    .await
    .unwrap_err();
    assert_eq!(stale.0, StatusCode::CONFLICT);
  }
}
