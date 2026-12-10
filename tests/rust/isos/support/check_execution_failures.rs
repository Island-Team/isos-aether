use super::*;

const PRIVATE_OUTPUT: &str = "fixture stderr and reply marker";
const NODE_TYPE: &str = "isos.process.fixture.reference@v0.2";
const CHECKER_SOURCE: &str = r#"
#include <stdio.h>
#include <string.h>
#include <unistd.h>

int main(void) {
  char mode[32];
  FILE *input = fopen("/inputs/sample", "r");
  if (!input || !fgets(mode, sizeof(mode), input)) return 2;
  fclose(input);
  fprintf(stderr, "%s\n", PRIVATE_OUTPUT);
  if (strcmp(mode, "malformed\n") == 0) {
    puts(PRIVATE_OUTPUT);
    return 0;
  }
  if (strcmp(mode, "oversized\n") == 0) {
    char reply[8193];
    memset(reply, 'x', sizeof(reply));
    return write(STDOUT_FILENO, reply, sizeof(reply)) == (ssize_t)sizeof(reply) ? 0 : 3;
  }
  if (strcmp(mode, "timeout\n") == 0) {
    for (;;) pause();
  }
  return 4;
}
"#;

#[test]
#[ignore = "requires bubblewrap user namespaces, a static C toolchain, and the IsOS owner binaries"]
fn checker_execution_failures_are_distinct_in_http_cli_and_history() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let manager = || {
    let mut command = manager(home);
    command.env_remove("ISOS_LOG_DIR");
    command
  };
  success(
    manager()
      .args(["config", "init", "--template", "mock"])
      .output()
      .unwrap(),
  );
  let bundle = home.join("fixture-package");
  fs::create_dir(&bundle).unwrap();
  let code = home.join("checker.c");
  fs::write(&code, CHECKER_SOURCE).unwrap();
  let executable = bundle.join("check");
  success(
    Command::new(std::env::var_os("CC").unwrap_or_else(|| "cc".into()))
      .args(["-std=c11", "-static", "-Wall", "-Wextra", "-Werror"])
      .arg(format!("-DPRIVATE_OUTPUT={}", json!(PRIVATE_OUTPUT)))
      .arg(&code)
      .arg("-o")
      .arg(&executable)
      .output()
      .unwrap(),
  );
  write_descriptor(
    &bundle,
    "0.3.0",
    json!({
      "entrypoint":"check", "sha256":digest(fs::read(&executable).unwrap()),
      "inputs":[{"id":"sample", "section":"host", "field":"reference"}]
    }),
  );
  let manifest_path = bundle.join("release.json");
  let mut manifest: Value = serde_json::from_slice(&fs::read(&manifest_path).unwrap()).unwrap();
  manifest["node_contributions"] = json!({
    "node_types":[{
      "id":NODE_TYPE, "core":"isos", "layer":"process", "group":"fixture",
      "kind":"software", "description":"Checker Apply fixture", "lifecycle":"process",
      "capabilities":["process"],"settings":[],"inputs":[],"outputs":[],
      "implementation":{"kind":"managed_process","interface":"mock-v1","version":"1","lifecycle_adapter":"mock-v1"}
    }],
    "processes":[{"node_type":NODE_TYPE,"entrypoint":"check","lifecycle_adapter":"mock-v1","resources":[]}]
  });
  fs::write(manifest_path, manifest.to_string()).unwrap();
  success(
    manager()
      .args(["pkg", "link", "test/reference", "1.0.0"])
      .arg(&bundle)
      .output()
      .unwrap(),
  );

  let reference = home.join("private-check-input.txt");
  let draft = format!("{CONFIG_TEMPLATE}[host]\nreference = {reference:?}\n");
  let draft_path = home.join("draft.toml");
  fs::write(&draft_path, &draft).unwrap();
  let (_server, client, api) = start_manager(manager(), Duration::from_secs(18));
  let cases = [
    ("malformed", "package_check_invalid_reply"),
    ("oversized", "package_check_invalid_reply"),
    ("exit", "package_check_process_failed"),
    ("timeout", "package_check_timeout"),
  ];
  let mut expected_history = Vec::new();
  let assert_public = |body: &Value| {
    let text = body.to_string();
    assert!(!text.contains(PRIVATE_OUTPUT), "{body}");
    assert!(!text.contains("private-check-input.txt"), "{body}");
    assert!(!text.contains("/inputs/sample"), "{body}");
  };
  for (mode, expected) in cases {
    fs::write(&reference, format!("{mode}\n")).unwrap();
    let started = Instant::now();
    let response: Value = client
      .post(format!("{api}/packages/config/check"))
      .json(&json!({
        "schema_version":"0.1.0", "id":"test/reference", "version":"1.0.0",
        "toml":draft,
      }))
      .send()
      .unwrap()
      .error_for_status()
      .unwrap()
      .json()
      .unwrap();
    if mode == "timeout" {
      assert!(started.elapsed() >= Duration::from_secs(9));
    }
    assert_eq!(response["ok"], true, "{response}");
    let data = &response["data"];
    assert_eq!(data["valid"], false, "{data}");
    assert_eq!(data["package_check"]["state"], "failed", "{data}");
    assert_eq!(data["package_check"]["reason"], expected, "{data}");
    assert_eq!(data["diagnostics"][0]["code"], expected, "{data}");
    let message = data["diagnostics"][0]["message"].as_str().unwrap();
    assert!(!message.is_empty());
    assert_eq!(data["package_check"]["message"], message);
    assert_public(&response);
    expected_history.push((expected, message.to_owned()));

    if mode == "malformed" {
      let result = manager()
        .args(["pkg", "config", "check", PIN])
        .arg(&draft_path)
        .output()
        .unwrap();
      assert!(!result.status.success());
      assert!(!String::from_utf8_lossy(&result.stderr).contains(PRIVATE_OUTPUT));
      assert_eq!(
        &serde_json::from_slice::<Value>(&result.stdout).unwrap(),
        data
      );
      expected_history.push((expected, message.to_owned()));
    }
  }

  let response: Value = client
    .get(format!("{api}/packages/config/check-history"))
    .query(&[("id", "test/reference"), ("version", "1.0.0")])
    .send()
    .unwrap()
    .error_for_status()
    .unwrap()
    .json()
    .unwrap();
  assert_public(&response);
  let entries = response["data"]["entries"].as_array().unwrap();
  assert_eq!(entries.len(), expected_history.len());
  for (entry, (reason, message)) in entries.iter().zip(expected_history.into_iter().rev()) {
    assert_eq!(entry["scope"], "draft");
    assert_eq!(entry["state"], "failed");
    assert_eq!(entry["reason"], reason);
    assert_eq!(entry["message"], message);
  }
  let journal =
    fs::read_to_string(home.join("data/isos/state/logging/default/package_config_checked.jsonl"))
      .unwrap();
  assert!(!journal.contains(PRIVATE_OUTPUT));
  assert!(!journal.contains("private-check-input.txt"));

  fs::write(reference, "malformed\n").unwrap();
  success(
    manager()
      .args(["pkg", "config", "import", PIN])
      .arg(draft_path)
      .args(["--revision", &digest(CONFIG_TEMPLATE)])
      .output()
      .unwrap(),
  );
  let graph_pool = home.join("config/graph-pool");
  let mut graph: Value =
    serde_json::from_slice(&fs::read(graph_pool.join("demo.nodes.json")).unwrap()).unwrap();
  let apply = |name: &str, graph: &Value| {
    let bytes = serde_json::to_vec(graph).unwrap();
    fs::write(graph_pool.join(format!("{name}.nodes.json")), &bytes).unwrap();
    let response = client
      .put(format!("{api}/graph"))
      .json(&json!({"schema_version":"0.1.0","pool_name":name,"revision":digest(&bytes)}))
      .send()
      .unwrap();
    (response.status(), response.json::<Value>().unwrap())
  };
  let (status, previous) = apply("previous", &graph);
  assert!(status.is_success(), "{previous}");
  let selection = home.join("data/isos/state/generated/default/selection.json");
  let previous_selection = fs::read(&selection).unwrap();
  graph["nodes"]["isos/process/fixture/reference"] =
    json!({"node_type":NODE_TYPE,"package":{"id":"test/reference","version":"1.0.0"}});
  graph["requirements"]["packages"] = json!({"test/reference":"1.0.0"});
  let (status, rejected) = apply("candidate", &graph);
  assert_eq!(
    status,
    reqwest::StatusCode::UNPROCESSABLE_ENTITY,
    "{rejected}"
  );
  assert_eq!(
    rejected["error"]["code"], "package_check_invalid_reply",
    "{rejected}"
  );
  assert_eq!(
    rejected["error"]["details"]["diagnostics"][0]["message"],
    entries.last().unwrap()["message"],
  );
  assert_public(&rejected);
  assert_eq!(fs::read(selection).unwrap(), previous_selection);
  let current: Value = client
    .get(format!("{api}/graph"))
    .send()
    .unwrap()
    .error_for_status()
    .unwrap()
    .json()
    .unwrap();
  assert_eq!(current["data"]["revision"], previous["data"]["revision"]);
}
