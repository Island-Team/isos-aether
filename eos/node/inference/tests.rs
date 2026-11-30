use super::*;
struct Stub {
  result: Result<Value, String>,
  calls: usize,
}
impl Provider for Stub {
  fn call(&mut self, _: &str, _: &Value) -> Result<Value, String> {
    self.calls += 1;
    self.result.clone()
  }
}
fn node(name: &str) -> Node {
  let d = definitions().find(|d| d.name == name).unwrap();
  Node::new(
    d.type_id,
    &json!({"provider_id":"local"}),
    "eos/inference/test/node",
    "run",
    "revision",
  )
  .unwrap()
}
fn request(value: Value) -> Value {
  json!({"run_id":"run","revision":"revision","port":"request","payload":{"sample":{"source_time_ns":1,"clock":"simulation","sequence":1,"frame_id":"sensor"},"request_id":"request1","request":value}})
}
fn jpeg() -> String {
  STANDARD.encode(include_bytes!("../../../crates/aether-node/tests/fixtures/camera.jpg"))
}
fn pcm() -> String {
  let mut bytes = b"RIFF".to_vec();
  bytes.extend_from_slice(&38u32.to_le_bytes());
  bytes.extend_from_slice(b"WAVEfmt ");
  bytes.extend_from_slice(&16u32.to_le_bytes());
  bytes.extend_from_slice(&1u16.to_le_bytes());
  bytes.extend_from_slice(&1u16.to_le_bytes());
  bytes.extend_from_slice(&16000u32.to_le_bytes());
  bytes.extend_from_slice(&32000u32.to_le_bytes());
  bytes.extend_from_slice(&2u16.to_le_bytes());
  bytes.extend_from_slice(&16u16.to_le_bytes());
  bytes.extend_from_slice(b"data");
  bytes.extend_from_slice(&2u32.to_le_bytes());
  bytes.extend_from_slice(&[0, 0]);
  STANDARD.encode(bytes)
}
fn cases() -> Vec<(&'static str, Value, Value)> {
  vec![
    (
      "objects",
      json!({"input":{"data_b64":jpeg()}}),
      json!({"objects":[],"object_count":0}),
    ),
    (
      "humans",
      json!({"input":{"data_b64":jpeg()}}),
      json!({"persons":[],"person_count":0}),
    ),
    (
      "pose",
      json!({"input":{"data_b64":jpeg()}}),
      json!({"persons":[],"person_count":0}),
    ),
    (
      "faces",
      json!({"operation":"recognize","input":{"data_b64":jpeg()}}),
      json!({"status":"success","operation":"recognize","data":{"faces":[],"face_count":0}}),
    ),
    (
      "asr",
      json!({"input":{"data_b64":pcm()}}),
      json!({"text":"hello"}),
    ),
    (
      "vad",
      json!({"input":{"data_b64":pcm()}}),
      json!({"speech":false,"probability":0.0,"segments":[]}),
    ),
    (
      "tts",
      json!({"text":"hello"}),
      json!({"data_b64":pcm(),"media_type":"audio/wav","format":"wav"}),
    ),
    (
      "vlm",
      json!({"messages":[{"role":"user","content":"hello"}]}),
      json!({"text":"hello"}),
    ),
  ]
}
#[test]
fn every_capability_validates_calls_preserves_provenance_and_stops() {
  for (name, input, result) in cases() {
    let mut node = node(name);
    let mut provider = Stub {
      result: Ok(result.clone()),
      calls: 0,
    };
    let envelope = request(input);
    let output = node.input(&envelope, &mut provider).unwrap();
    assert_eq!(provider.calls, 1);
    assert_eq!(output[0]["payload"]["result"], result);
    assert_eq!(
      output[0]["payload"]["sample"],
      envelope["payload"]["sample"]
    );
    assert_eq!(output[0]["payload"]["run_id"], "run");
    assert!(node
      .input(&envelope, &mut provider)
      .unwrap_err()
      .contains("stale"));
    node.stop();
    assert!(!node.health());
    assert!(node
      .input(&envelope, &mut provider)
      .unwrap_err()
      .contains("stopped"));
    assert_eq!(provider.calls, 1);
  }
}
#[test]
fn every_capability_rejects_bad_schema_and_sanitizes_provider_failure() {
  for (name, input, _) in cases() {
    let mut node = node(name);
    let mut provider = Stub {
      result: Err("private endpoint secret".into()),
      calls: 0,
    };
    assert!(node
      .input(&request(json!({"unknown":true})), &mut provider)
      .is_err());
    assert_eq!(provider.calls, 0);
    assert_eq!(
      node.input(&request(input), &mut provider).unwrap_err(),
      "inference provider failed"
    );
  }
}
#[test]
fn run_revision_and_source_sequence_are_fenced() {
  let mut node = node("objects");
  let mut provider = Stub {
    result: Ok(json!({"objects":[],"object_count":0})),
    calls: 0,
  };
  let mut input = request(json!({"input":{"data_b64":jpeg()}}));
  input["run_id"] = json!("other");
  assert!(node.input(&input, &mut provider).is_err());
  input["run_id"] = json!("run");
  input["revision"] = json!("other");
  assert!(node.input(&input, &mut provider).is_err());
  assert_eq!(provider.calls, 0);
}
#[test]
fn cross_field_counts_boxes_audio_and_face_identity_are_checked() {
  for bad in [
    json!({"objects":[],"object_count":1}),
    json!({"objects":[{"label":"x","confidence":0.5,"bbox":[2,0,1,1]}],"object_count":1}),
  ] {
    let mut provider = Stub {
      result: Ok(bad),
      calls: 0,
    };
    assert!(node("objects")
      .input(
        &request(json!({"input":{"data_b64":jpeg()}})),
        &mut provider
      )
      .is_err());
  }
  assert!(semantic(&json!({"speech":true,"probability":0.0,"segments":[]})).is_err());
  assert!(semantic(&json!({"segments":[{"start_s":2.0,"end_s":1.0}]})).is_err());
  assert!(semantic(&json!({"input":{"data_b64":"!!!!"}})).is_err());
  assert!(media::wav(&json!("YWJjZA=="), true).is_err());
  let mut provider = Stub {
    result: Ok(json!({"status":"success","operation":"register","data":{"name":"other"}})),
    calls: 0,
  };
  assert!(node("faces")
    .input(
      &request(json!({"operation":"register","name":"alice","input":{"data_b64":jpeg()}})),
      &mut provider
    )
    .is_err());
}
#[test]
fn streaming_depth_and_wrong_wav_format_reject_before_provider() {
  for name in ["asr", "vad", "tts"] {
    let (_, mut input, _) = cases()
      .into_iter()
      .find(|(case, _, _)| *case == name)
      .unwrap();
    input["stream"] = json!(true);
    let mut provider = Stub {
      result: Ok(json!({})),
      calls: 0,
    };
    assert!(node(name).input(&request(input), &mut provider).is_err());
    assert_eq!(provider.calls, 0);
  }
  let mut provider = Stub {
    result: Ok(json!({})),
    calls: 0,
  };
  assert!(node("pose")
    .input(
      &request(json!({"input":{"data_b64":jpeg()},"depth_scale":0.001})),
      &mut provider
    )
    .is_err());
  assert!(node("humans")
    .input(
      &request(json!({"input":{"data_b64":jpeg()},"depth_scale":0.001})),
      &mut provider
    )
    .is_err());
  assert!(node("vad")
    .input(
      &request(json!({"input":{"data_b64":jpeg()}})),
      &mut provider
    )
    .is_err());
  assert_eq!(provider.calls, 0);
}
#[test]
fn jpeg_frame_path_checks_encoding_dimensions_and_converts_face_operation() {
  let jpeg = jpeg();
  let mut envelope = request(json!({}));
  envelope["port"] = json!("frame");
  envelope["payload"] = json!({"sample":envelope["payload"]["sample"],"width_px":2,"height_px":1,"encoding":"jpeg","data":jpeg});
  let mut provider = Stub {
    result: Ok(
      json!({"status":"success","operation":"recognize","data":{"faces":[],"face_count":0}}),
    ),
    calls: 0,
  };
  assert!(node("faces").input(&envelope, &mut provider).is_ok());
  envelope["payload"]["width_px"] = json!(3);
  assert!(node("faces").input(&envelope, &mut provider).is_err());
}
#[test]
fn invalid_settings_and_oversized_messages_fail_closed() {
  let d = definitions().next().unwrap();
  for settings in [
    json!({}),
    json!({"provider_id":"../secret"}),
    json!({"provider_id":"local","timeout_ms":1001}),
    json!({"provider_id":"local","extra":true}),
  ] {
    assert!(Node::new(d.type_id, &settings, "node", "run", "rev").is_err());
  }
  assert!(bounded(&json!("x".repeat(MAX_PAYLOAD_BYTES))).is_err());
}

#[test]
fn vision_requests_reject_invalid_jpeg_and_explicit_non_jpeg_media_before_provider() {
  let fake = STANDARD.encode([0xff, 0xd8, 0xff, 0xc0, 0, 7, 8, 0, 1, 0, 2, 0xff, 0xd9]);
  let mut provider = Stub {
    result: Ok(json!({"objects":[],"object_count":0})),
    calls: 0,
  };
  for name in ["objects", "humans", "pose", "faces", "vlm"] {
    for input in [
      json!({"data_b64":fake}),
      json!({"data_b64":jpeg(),"media_type":"image/png"}),
      json!({"data_b64":"YWJjZA=="}),
    ] {
      let mut body = json!({"input":input});
      if name == "faces" {
        body["operation"] = json!("recognize");
      }
      if name == "vlm" {
        body["messages"] = json!([{"role":"user","content":"describe"}]);
      }
      assert!(node(name).input(&request(body), &mut provider).is_err());
    }
  }
  assert_eq!(provider.calls, 0);
}

#[test]
fn sequence_domains_are_independent_per_producer_port_clock_and_frame() {
  let mut node = node("objects");
  let mut provider = Stub {
    result: Ok(json!({"objects":[],"object_count":0})),
    calls: 0,
  };
  let mut frame = request(json!({}));
  frame["port"] = json!("frame");
  frame["source_node"] = json!("eos/hardware/test/camera");
  frame["source_port"] = json!("frame");
  frame["payload"] = json!({"sample":{"source_time_ns":100,"clock":"simulation","sequence":100,"frame_id":"sensor"},"width_px":2,"height_px":1,"encoding":"jpeg","data":jpeg()});
  assert!(node.input(&frame, &mut provider).is_ok());
  let mut next = request(json!({"input":{"data_b64":jpeg()}}));
  next["source_node"] = json!("ei/cognition/test/request");
  next["source_port"] = json!("request");
  assert!(node.input(&next, &mut provider).is_ok());
  assert!(node
    .input(&next, &mut provider)
    .unwrap_err()
    .contains("stale"));
  next["source_node"] = json!("ei/cognition/test/other");
  assert!(node.input(&next, &mut provider).is_ok());
  next["source_port"] = json!("other");
  assert!(node.input(&next, &mut provider).is_ok());
  next["payload"]["sample"]["clock"] = json!("monotonic");
  assert!(node.input(&next, &mut provider).is_ok());
  next["payload"]["sample"]["frame_id"] = json!("other");
  assert!(node.input(&next, &mut provider).is_ok());
  assert_eq!(provider.calls, 6);
}

#[test]
fn direct_source_fallback_is_port_scoped_and_source_map_is_bounded() {
  let mut node = node("objects");
  let mut provider = Stub {
    result: Ok(json!({"objects":[],"object_count":0})),
    calls: 0,
  };
  for index in 0..MAX_SOURCES {
    let mut input = request(json!({"input":{"data_b64":jpeg()}}));
    input["payload"]["sample"]["frame_id"] = json!(format!("sensor{index}"));
    assert!(node.input(&input, &mut provider).is_ok());
  }
  let input = request(json!({"input":{"data_b64":jpeg()}}));
  assert!(node
    .input(&input, &mut provider)
    .unwrap_err()
    .contains("source limit"));
  assert_eq!(provider.calls, MAX_SOURCES);
}

#[test]
fn whitespace_sample_frame_and_request_identity_reject_before_provider() {
  let mut provider = Stub {
    result: Ok(json!({"objects":[],"object_count":0})),
    calls: 0,
  };
  let mut input = request(json!({"input":{"data_b64":jpeg()}}));
  input["payload"]["sample"]["frame_id"] = json!("   ");
  assert!(node("objects").input(&input, &mut provider).is_err());
  input["payload"]["sample"]["frame_id"] = json!("sensor");
  input["payload"]["request_id"] = json!("   ");
  assert!(node("objects").input(&input, &mut provider).is_err());
  assert_eq!(provider.calls, 0);
}

#[test]
fn decoded_jpeg_budget_rejects_large_headers_before_pixel_allocation() {
  let mut bytes = include_bytes!("../../../crates/aether-node/tests/fixtures/camera.jpg").to_vec();
  let offset = bytes
    .windows(2)
    .position(|pair| pair == [0xff, 0xc0])
    .expect("baseline fixture");
  bytes[offset + 5..offset + 7].copy_from_slice(&8192u16.to_be_bytes());
  bytes[offset + 7..offset + 9].copy_from_slice(&8192u16.to_be_bytes());
  assert!(media::jpeg(&json!(STANDARD.encode(bytes)))
    .unwrap_err()
    .contains("bound"));
}

#[test]
fn face_list_and_delete_do_not_require_image_input() {
  for (body, response) in [
    (
      json!({"operation":"list"}),
      json!({"status":"success","operation":"list","data":{"names":["alice"]}}),
    ),
    (
      json!({"operation":"delete","name":"alice"}),
      json!({"status":"success","operation":"delete","data":{"deleted":"alice"}}),
    ),
  ] {
    let mut provider = Stub {
      result: Ok(response),
      calls: 0,
    };
    assert!(node("faces").input(&request(body), &mut provider).is_ok());
    assert_eq!(provider.calls, 1);
  }
}

#[test]
fn direct_frame_and_request_ports_have_independent_sequences() {
  let mut node = node("objects");
  let mut provider = Stub {
    result: Ok(json!({"objects":[],"object_count":0})),
    calls: 0,
  };
  let mut frame = request(json!({}));
  frame["port"] = json!("frame");
  frame["payload"] = json!({"sample":{"source_time_ns":100,"clock":"simulation","sequence":100,"frame_id":"sensor"},"width_px":2,"height_px":1,"encoding":"jpeg","data":jpeg()});
  assert!(node.input(&frame, &mut provider).is_ok());
  let input = request(json!({"input":{"data_b64":jpeg()}}));
  assert!(node.input(&input, &mut provider).is_ok());
  assert!(node
    .input(&input, &mut provider)
    .unwrap_err()
    .contains("stale"));
  assert_eq!(provider.calls, 2);
}
