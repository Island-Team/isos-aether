use super::*;
use std::sync::Barrier;

const NODE_TYPE: &str = "isos.process.fixture.reference@v0.2";
const CHECKER_SOURCE: &str = r#"
#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdio.h>
#include <string.h>
#include <sys/random.h>
#include <time.h>

int main(void) {
  char mode[32];
  FILE *input = fopen("/inputs/sample", "r");
  if (!input || !fgets(mode, sizeof(mode), input)) return 2;
  fclose(input);
  uint64_t invocation;
  if (getrandom(&invocation, sizeof(invocation), 0) != sizeof(invocation)) return 3;
  const struct timespec delay = { .tv_sec = 2 };
  if (nanosleep(&delay, NULL) != 0) return 4;
  const char *status = strcmp(mode, "accept\n") == 0 ? "ok" : "error";
  printf("{\"status\":\"%s\",\"message\":\"Invocation %016" PRIx64 "\"}\n",
         status, invocation);
  return 0;
}
"#;

fn link_checker(home: &Path) {
  let bundle = home.join("fixture-package");
  fs::create_dir(&bundle).unwrap();
  let source = home.join("checker.c");
  fs::write(&source, CHECKER_SOURCE).unwrap();
  let executable = bundle.join("check");
  success(
    Command::new(std::env::var_os("CC").unwrap_or_else(|| "cc".into()))
      .args(["-std=c11", "-static", "-Wall", "-Wextra", "-Werror"])
      .arg(source)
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
      "id":NODE_TYPE,"core":"isos","layer":"process","group":"fixture",
      "kind":"software","description":"Checker reuse fixture","lifecycle":"process",
      "capabilities":["process"],"settings":[],"inputs":[],"outputs":[],
      "implementation":{"kind":"managed_process","interface":"mock-v1","version":"1","lifecycle_adapter":"mock-v1"}
    }],
    "processes":[{"node_type":NODE_TYPE,"entrypoint":"check","lifecycle_adapter":"mock-v1","resources":[]}]
  });
  fs::write(manifest_path, manifest.to_string()).unwrap();
  success(
    manager(home)
      .args(["pkg", "link", "test/reference", "1.0.0"])
      .arg(bundle)
      .output()
      .unwrap(),
  );
}

#[test]
#[ignore = "requires bubblewrap user namespaces, a static C toolchain, and the IsOS owner binaries"]
fn overlapping_cli_and_http_checks_share_verified_inputs_and_retry_rejections() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  success(
    manager(home)
      .args(["config", "init", "--template", "mock"])
      .output()
      .unwrap(),
  );
  link_checker(home);
  let reference = home.join("operator-reference.txt");
  fs::write(&reference, "accept\n").unwrap();
  let draft_content = format!("{CONFIG_TEMPLATE}[host]\nreference = {reference:?}\n");
  let draft = home.join("draft.toml");
  fs::write(&draft, &draft_content).unwrap();
  let save = |revision: &str| {
    success(
      manager(home)
        .args(["pkg", "config", "import", PIN])
        .arg(&draft)
        .args(["--revision", revision])
        .output()
        .unwrap(),
    );
  };
  save(&digest(CONFIG_TEMPLATE));

  let graph_pool = home.join("config/graph-pool");
  let mut graph: Value =
    serde_json::from_slice(&fs::read(graph_pool.join("demo.nodes.json")).unwrap()).unwrap();
  graph["nodes"]["isos/process/fixture/reference"] =
    json!({"node_type":NODE_TYPE,"package":{"id":"test/reference","version":"1.0.0"}});
  graph["requirements"]["packages"] = json!({"test/reference":"1.0.0"});
  let graph_bytes = serde_json::to_vec(&graph).unwrap();
  fs::write(graph_pool.join("check-reuse.nodes.json"), &graph_bytes).unwrap();
  let graph_revision = digest(graph_bytes);
  let mut server = manager(home);
  server.env_remove("ISOS_LOG_DIR");
  let (_server, client, api) = start_manager(server, Duration::from_secs(12));
  let http = |selection: bool, config: &str| -> Value {
    let mut request = client.post(format!("{api}/packages/config/check"));
    if selection {
      request = request.query(&[
        ("graph", "check-reuse"),
        ("graph_revision", &graph_revision),
      ]);
    }
    let response: Value = request
      .json(&json!({
        "schema_version":"0.1.0", "id":"test/reference", "version":"1.0.0", "toml":config,
      }))
      .send()
      .unwrap()
      .error_for_status()
      .unwrap()
      .json()
      .unwrap();
    assert_eq!(response["ok"], true, "{response}");
    response["data"].clone()
  };
  let cli = |selection: bool| -> Value {
    let mut command = manager(home);
    command.args(["pkg", "config", "check", PIN]).arg(&draft);
    if selection {
      command.args([
        "--graph",
        "check-reuse",
        "--graph-revision",
        &graph_revision,
      ]);
    }
    let output = command.output().unwrap();
    let result: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
      panic!(
        "{error}; stderr={}",
        String::from_utf8_lossy(&output.stderr)
      )
    });
    assert_eq!(output.status.success(), result["valid"], "{result}");
    result
  };
  let overlap = |selection: bool, config: &str| {
    let start = Barrier::new(2);
    thread::scope(|scope| {
      let cli_result = scope.spawn(|| {
        start.wait();
        cli(selection)
      });
      start.wait();
      let http_result = http(selection, config);
      assert_eq!(cli_result.join().unwrap(), http_result);
      http_result
    })
  };
  let status = |config: &str| {
    let response: Value = client
      .get(format!("{api}/packages/config/check-status"))
      .query(&[
        ("id", "test/reference"),
        ("version", "1.0.0"),
        ("graph", "check-reuse"),
        ("graph_revision", &graph_revision),
      ])
      .send()
      .unwrap()
      .error_for_status()
      .unwrap()
      .json()
      .unwrap();
    assert_eq!(response["ok"], true, "{response}");
    assert_eq!(response["data"]["config_revision"], digest(config));
    response["data"]["state"].clone()
  };

  let draft_result = overlap(false, &draft_content);
  assert_eq!(draft_result["package_check"]["state"], "passed");
  assert_eq!(status(&draft_content), "unchecked");
  let selected = overlap(true, &draft_content);
  assert_eq!(selected["package_check"]["state"], "passed");
  assert_ne!(
    selected["package_check"]["message"],
    draft_result["package_check"]["message"]
  );

  let reformatted = format!("# Configuration comment\n{draft_content}");
  fs::write(&draft, &reformatted).unwrap();
  save(&digest(&draft_content));
  assert_eq!(status(&reformatted), "checked");
  assert_eq!(http(true, &reformatted), selected);
  let response: Value = client
    .put(format!("{api}/graph"))
    .json(&json!({"schema_version":"0.1.0","pool_name":"check-reuse","revision":graph_revision}))
    .send()
    .unwrap()
    .json()
    .unwrap();
  assert_eq!(response["ok"], true, "{response}");
  assert_eq!(http(true, &reformatted), selected);

  fs::write(&reference, "reject\n").unwrap();
  assert_eq!(status(&reformatted), "unchecked");
  let rejected = overlap(true, &reformatted);
  assert_eq!(rejected["package_check"]["state"], "rejected");
  let retried = http(true, &reformatted);
  assert_eq!(retried["package_check"]["state"], "rejected");
  assert_ne!(
    rejected["package_check"]["message"],
    retried["package_check"]["message"]
  );
  fs::write(&reference, "accept\n").unwrap();
  assert_eq!(status(&reformatted), "checked");
}
