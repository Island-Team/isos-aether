use super::{assert_success, fixture_archive_contents, output, seed};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

#[test]
fn migrates_only_the_verified_named_config_to_its_uuid_slot_offline() {
  let temp = tempfile::tempdir().unwrap();
  let home = temp.path();
  let uuid = "16ecf74b-ff53-4eb3-a849-1f49b2ead970";
  let other_uuid = "17ed24c7-fa43-49d5-9de4-90a74915966b";
  let other = home.join("other");
  fs::create_dir(&other).unwrap();
  fs::create_dir(home.join("config")).unwrap();
  let (release, asset) = fixture_archive_contents(home, "camera", "1.0.0", uuid, true);
  let (other_release, other_asset) =
    fixture_archive_contents(&other, "camera", "1.0.0", other_uuid, true);
  let authority = home.join("config/package-centers.toml");
  let expiry = chrono::Utc::now().timestamp() + 1800;
  fs::write(
    &authority,
    seed(home, "original", expiry, json!([release]))
      + &seed(home, "other", expiry, json!([other_release])),
  )
  .unwrap();
  let cli_at = |home: &Path, args: &[&str]| {
    Command::new(env!("CARGO_BIN_EXE_isos"))
      .arg("pkg")
      .args(args)
      .env("ISOS_HOME", home)
      .env("PATH", "")
      .env_remove("ISOS_CONFIG")
      .env_remove("ISOS_DEPLOYMENT")
      .env_remove("ISOS_PROFILE")
      .output()
      .unwrap()
  };
  let cli = |args: &[&str]| cli_at(home, args);
  let named = "lab/camera@1.0.0";
  let install = |center: &str, asset: &Path, use_uuid: bool| {
    let mut args = vec![
      "install",
      named,
      "--center",
      center,
      "--asset",
      asset.to_str().unwrap(),
    ];
    if use_uuid {
      args.push("--uuid-store");
    }
    let preview = cli(&args);
    assert!(!preview.status.success());
    let plan: Value = serde_json::from_slice(&preview.stdout)
      .unwrap_or_else(|err| panic!("{err}: {}", String::from_utf8_lossy(&preview.stderr)));
    args.extend(["--approve-plan", plan["approval"].as_str().unwrap()]);
    assert_success(cli(&args));
  };
  install("original", &asset, false);
  install("original", &asset, true);
  install("other", &other_asset, true);
  fs::remove_file(authority).unwrap();
  fs::remove_dir_all(home.join("data/isos/package-indices")).unwrap();

  let selected = format!("{uuid}@1.0.0");
  let foreign = format!("{other_uuid}@1.0.0");
  let settings = home.join("data/isos/state/package-config/default");
  let source = settings.join("lab/camera/1.0.0/package.toml");
  let uuid_settings = |uuid: &str| {
    settings
      .join(".identity-v1")
      .join(uuid)
      .join("1.0.0/package.toml")
  };
  let destination = uuid_settings(uuid);
  let ignored = uuid_settings(other_uuid);
  let draft = home.join("camera-config.toml");
  let import = |pin: &str, source: &str| {
    let shown = assert_success(cli(&["config", "show", pin]));
    let shown = String::from_utf8(shown.stdout).unwrap();
    let revision = hex::encode(Sha256::digest(shown.strip_suffix('\n').unwrap()));
    fs::write(&draft, source).unwrap();
    assert_success(cli(&[
      "config",
      "import",
      pin,
      draft.to_str().unwrap(),
      "--revision",
      &revision,
    ]));
  };
  let config = |gain: u8| {
    format!("# private operator note\n[package]\nid = 'lab/camera'\n[host]\ngain = {gain}\n")
  };
  let migrate = ["config", "migrate", named, &selected];
  let approve = |plan: &Value| {
    let args = [
      migrate.as_slice(),
      &["--approve-plan", plan["approval"].as_str().unwrap()],
    ]
    .concat();
    cli(&args)
  };

  assert!(
    !cli(&migrate).status.success(),
    "a template is not a saved override"
  );
  import(named, &config(8));
  assert!(
    !cli(&["config", "migrate", named, &foreign])
      .status
      .success()
  );
  assert!(!ignored.exists());
  let redirected = home.join("redirected-config");
  fs::create_dir(&redirected).unwrap();
  let identity_root = settings.join(".identity-v1");
  std::os::unix::fs::symlink(&redirected, &identity_root).unwrap();
  assert!(!cli(&migrate).status.success());
  assert_eq!(fs::read_dir(&redirected).unwrap().count(), 0);
  fs::remove_file(&identity_root).unwrap();

  let preview = output(cli(&migrate));
  assert!(!preview.to_string().contains("private operator note"));
  assert_eq!(fs::read_to_string(&source).unwrap(), config(8));
  assert!(!destination.exists());

  let separate = home.join("separate-profile");
  fs::create_dir_all(separate.join("config")).unwrap();
  fs::write(
    separate.join("config/profile.json"),
    json!({"name":"separate-profile","home":separate,"store":home.join("data/isos/state/packages")})
      .to_string(),
  )
  .unwrap();
  let separate_source = separate.join("data/isos/state/package-config/default/lab/camera/1.0.0");
  fs::create_dir_all(&separate_source).unwrap();
  fs::copy(&source, separate_source.join("package.toml")).unwrap();
  let separate_plan = output(cli_at(&separate, &migrate));
  assert_ne!(separate_plan["approval"], preview["approval"]);
  assert_eq!(
    separate_plan["source_receipt_sha256"],
    preview["source_receipt_sha256"]
  );
  assert_eq!(separate_plan["config_revision"], preview["config_revision"]);
  let args = [
    migrate.as_slice(),
    &["--approve-plan", preview["approval"].as_str().unwrap()],
  ]
  .concat();
  assert!(!cli_at(&separate, &args).status.success());
  assert!(
    !separate
      .join("data/isos/state/package-config/default/.identity-v1")
      .exists()
  );

  import(named, &config(9));
  assert!(!approve(&preview).status.success());
  assert!(!destination.exists());
  let preview = output(cli(&migrate));
  assert_eq!(preview["destination_exists"], false);
  assert_eq!(output(approve(&preview))["destination_exists"], true);
  assert_eq!(output(approve(&preview))["destination_exists"], true);
  assert_eq!(fs::read_to_string(&source).unwrap(), config(9));
  assert_eq!(fs::read_to_string(&destination).unwrap(), config(9));
  assert_eq!(
    fs::metadata(&destination).unwrap().permissions().mode() & 0o777,
    0o600
  );
  assert!(!ignored.exists());

  let preview = output(cli(&migrate));
  assert_success(approve(&preview));
  assert_eq!(fs::read_to_string(&destination).unwrap(), config(9));
  import(&selected, &config(10));
  assert!(!approve(&preview).status.success());
  assert!(!cli(&migrate).status.success());
  assert_eq!(fs::read_to_string(&destination).unwrap(), config(10));
  assert_eq!(fs::read_to_string(&source).unwrap(), config(9));
}
