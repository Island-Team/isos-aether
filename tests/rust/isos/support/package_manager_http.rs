use reqwest::blocking::Client;
use std::{
  net::TcpListener,
  path::Path,
  process::{Child, Command, Stdio},
  thread,
  time::{Duration, Instant},
};

pub(super) fn command(home: &Path) -> Command {
  let mut command = Command::new(env!("CARGO_BIN_EXE_isos"));
  command
    .env("ISOS_HOME", home)
    .env("XDG_DATA_HOME", home.join("xdg-data"))
    .env("XDG_CONFIG_HOME", home.join("xdg-config"))
    .env("XDG_RUNTIME_DIR", home.join("xdg-run"))
    .env("PATH", "")
    .env_remove("ISOS_CONFIG")
    .env_remove("ISOS_DEPLOYMENT")
    .env_remove("ISOS_MODE")
    .env_remove("ISOS_PROFILE");
  command
}

pub(super) struct RunningManager(Child);

impl Drop for RunningManager {
  fn drop(&mut self) {
    let _ = self.0.kill();
    let _ = self.0.wait();
  }
}

pub(super) fn manager(home: &Path) -> (RunningManager, Client, String) {
  let port = TcpListener::bind("127.0.0.1:0")
    .unwrap()
    .local_addr()
    .unwrap()
    .port();
  let mut server = RunningManager(
    command(home)
      .args(["serve", "--no-ui"])
      .env("ISOS_HTTP_PORT", port.to_string())
      .stdout(Stdio::null())
      .spawn()
      .unwrap(),
  );
  let client = Client::builder()
    .no_proxy()
    .timeout(Duration::from_secs(5))
    .build()
    .unwrap();
  let api = format!("http://127.0.0.1:{port}/api/isos/v1");
  let deadline = Instant::now() + Duration::from_secs(10);
  while client.get(format!("{api}/system/version")).send().is_err() {
    assert!(
      Instant::now() < deadline && server.0.try_wait().unwrap().is_none(),
      "IsOS manager did not become ready"
    );
    thread::sleep(Duration::from_millis(25));
  }
  (server, client, api)
}
