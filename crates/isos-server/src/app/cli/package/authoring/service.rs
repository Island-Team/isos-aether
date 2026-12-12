//! Create the language-independent source layout for a managed external service.

use super::{Source, configuration, source_manifest};
use anyhow::Result;
use serde_json::json;
use std::{fs, path::Path};

const SERVICE: &str = "camera";
const ENTRYPOINT: &str = "bin/service";
const LAUNCH: &str = "launch.json";

pub(super) fn scaffold(stage: &Path, source: &mut Source) -> Result<()> {
  fs::create_dir(stage.join("bin"))?;
  fs::create_dir(stage.join("config"))?;

  let launch = json!([{
    "id": SERVICE,
    "entrypoint": ENTRYPOINT,
    "args": ["${socket}"],
    "config_service_type": SERVICE,
    "node_types": ["eos.hardware.camera.device@v0.2"],
    "environment": [{"name": "CAMERA_DEVICE_ID", "value": "${config.service.device_id}"}]
  }]);
  fs::write(stage.join(LAUNCH), source_manifest::encode_json(&launch)?)?;

  let descriptor = json!({
    "contract": "isos.package-config@v1",
    "schema_version": "0.1.0",
    "sections": [{
      "id": "package",
      "label": {"en": "Package", "cn": "软件包"},
      "description": {"en": "Exact package identity.", "cn": "软件包的精确标识。"},
      "fields": [{
        "name": "id",
        "type": "string",
        "required": true,
        "label": {"en": "Package ID", "cn": "软件包 ID"},
        "description": {"en": "ID from isos-package.toml.", "cn": "isos-package.toml 中的 ID。"}
      }]
    }, {
      "id": "host",
      "label": {"en": "Host", "cn": "主机"},
      "description": {"en": "Host settings shared by services in this package.", "cn": "此软件包中各服务共享的主机设置。"},
      "fields": []
    }, {
      "id": format!("services.{SERVICE}"),
      "label": {"en": "Camera service", "cn": "相机服务"},
      "description": {"en": "Configuration for the external camera service.", "cn": "外部相机服务配置。"},
      "fields": [{
        "name": "device_id",
        "type": "string",
        "required": true,
        "label": {"en": "Device ID", "cn": "设备 ID"},
        "description": {"en": "Use the same device ID in the graph adapter settings.", "cn": "使用图中适配器设置的设备 ID。"}
      }]
    }]
  });
  let descriptor_path = configuration::SOURCE_DESCRIPTOR;
  let template_path = configuration::SOURCE_TEMPLATE;
  fs::write(
    stage.join(descriptor_path),
    source_manifest::encode_json(&descriptor)?,
  )?;
  fs::write(
    stage.join(template_path),
    format!(
      "[package]\nid = {:?}\n\n[host]\n\n[services.{SERVICE}]\ndevice_id = \"camera0\"\n",
      source.package.id
    ),
  )?;

  source.launch = Some(LAUNCH.into());
  source.files.push(ENTRYPOINT.into());
  source.package_config = Some(configuration::Configuration {
    descriptor: descriptor_path.into(),
    template: template_path.into(),
    checker: None,
  });
  Ok(())
}
