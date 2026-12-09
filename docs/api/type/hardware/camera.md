# Camera

This page supports main-chain type review. Draft entries describe request intent and candidate inputs. Type IDs, encoding, validation and routing are pending. The current graph camera route is read-only. The frame request applies to the direct-only mock camera.

| Request | Inputs | Status |
| --- | --- | --- |
| Request a frame | Source time, sample sequence and frame for the existing direct mock request | Current payload |
| Capture burst | Frame count and capture interval | Draft |
| Select stream profile | Advertised resolution, format and rate profile | Draft |
| Start / stop stream | Configured stream identifier | Draft |
| Set exposure | Automatic exposure or manual exposure duration | Draft |
| Set gain | Automatic gain or a manual value in a declared unit | Draft |
| Set focus | Automatic focus or a declared manual focus setting | Draft |
| Set region of interest | Pixel rectangle in the selected image profile | Draft |

## Current payloads

<a id="image-frame"></a><a id="doc-types-hardware-imageframev02"></a>

### `image_frame@v0.2`

`image_frame@v0.2` uses JSON v1 and the shared observation sample structure.

| Field | Type / unit | Validation |
| --- | --- | --- |
| `sample` | object / source clock | Required source_time_ns, clock, sequence and frame_id; see [sample][doc:types.hardware.sample]. |
| `width_px`, `height_px` | integer / px | Required positive dimensions. |
| `encoding` | enum / — | Required jpeg or rgb8. |
| `data` | string / base64 | Required bounded image bytes; decoded rgb8 length equals width × height × 3 and decoded JPEG dimensions must match. |

The built-in descriptor recommends a 20 MiB encoded JSON payload and uses that bound by default. An explicitly admitted image pool or source observation may select a larger finite byte limit; EOS propagates that limit through the source, pass-through writer and matching export caches and checks the complete memory plan. There is no fixed 4K, 8K or other resolution ceiling in this payload type. Dimensions, encoding, byte length and the exact schema still require validation; unsupported device, codec or transport paths can impose separate limits. Other registered types retain their descriptor byte ceilings. See [pool sizing][doc:sdk.eos.pools]. Unknown fields reject. Exact schemas are in [registry](../../../../eos/core/profile/src/registry.rs).

```json
{
  "sample": {
    "source_time_ns": 1000000000,
    "clock": "monotonic",
    "sequence": 7,
    "frame_id": "camera_optical"
  },
  "width_px": 2,
  "height_px": 2,
  "encoding": "rgb8",
  "data": "AAAAAAAAAAAAAAAA"
}
```

This is the domain payload, not the binary WebSocket framing. Actual Vision JPEG delivery and external native capture support remain constrained by their separate interfaces. Registering this type supplies no camera or capture route.

EOS native [media ABI v3][doc:sdk.native.binary-media-abi-v3] carries the same fields as small JSON metadata with raw image bytes separately; `data` is omitted only at that qualified native boundary. JSON payloads retain the exact base64 field above. This transport optimization does not change the domain type ID or its version.

<a id="point-cloud"></a>

### `point_cloud@v0.2`

`point_cloud@v0.2` is a bounded JSON XYZ cloud. Its registered schema in [the node declarations](../../../../contract/schemas/node/point_cloud.v0.2.schema.json) is authoritative.

| Field | Type / unit | Meaning and validation |
| --- | --- | --- |
| `frame_id` | string / coordinate-frame identity | Required nonblank value, at most 128 characters. |
| `clock` | enum / clock domain | Required `system`, `monotonic` or `simulation`. |
| `source_time_ns` | integer / ns | Required nonnegative source measurement timestamp. |
| `sequence` | integer / sample sequence | Required nonnegative producer sequence, distinct from pool publication order. |
| `points` | array / metres | Required, at most 262144 entries; each is exactly three finite coordinates within ±1000000 metres. Empty clouds are allowed. |

Unknown fields reject; encoded payload is at most 16 MiB. This declaration provides a data format, not a point-cloud capture, calibration, filtering or fusion algorithm. The older `point_cloud_ref@v0.2` remains a separate artifact-reference contract.

<a id="sample-request"></a>

### `sample_request@v0.2`

Version 0.2, application/json, json_v1; maximum encoded payload 16,384 bytes, with unknown fields rejected.

| Field | Type / validation | Unit | Purpose | Absence / compatibility |
| --- | --- | --- | --- | --- |
| `source_time_ns` | integer ≥0 | ns | Requested source time | required; no default |
| `sequence` | integer ≥1 | samples | Requested sample sequence | required; no default |
| `frame_id` | nonempty string ≤128 | — | Declared frame | required; no default |
| `clock` | monotonic | — | Clock identity | required constant |

A valid JSON payload:

```json
{
  "source_time_ns": 1000000000,
  "sequence": 7,
  "frame_id": "camera_optical",
  "clock": "monotonic"
}
```

<!-- doc-reading:start -->
**Read before this:** [Project README][doc:project] → [Shared hardware payloads][doc:types.hardware]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/type/hardware</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Torso, lift and gimbal](auxiliary.md)
  - [Mobile base](base.md)
  - [Chore requests](chore.md)
  - [Hand and gripper](hand.md)
  - [Manipulator](manipulator.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:project]: <../../../../README.md>
[doc:sdk.eos.pools]: <../../../specs/core/eos/pool-sdk.md>
[doc:sdk.native.binary-media-abi-v3]: <../../node/native.md#doc-sdk-native-binary-media-abi-v3>
[doc:types.hardware]: <../hardware.md>
[doc:types.hardware.sample]: <../hardware.md#doc-types-hardware-sample>
<!-- doc-links:end -->
