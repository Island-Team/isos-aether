include!(concat!(env!("OUT_DIR"), "/inference_vision_modules.rs"));

fn validate_request(request: &serde_json::Value, frame: bool) -> Result<(), String> {
  if request.get("input").is_some() {
    if request["input"]
      .get("media_type")
      .is_some_and(|value| value != "image/jpeg")
    {
      return Err("vision inference requires JPEG input".into());
    }
    if !frame {
      crate::inference::media::jpeg(&request["input"]["data_b64"])?;
    }
  }
  Ok(())
}
