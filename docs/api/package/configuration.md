# Package configuration and checkers

[中文][doc:sdk.package.configuration:zh] · [Package overview][doc:sdk.package]

Declare the configuration form, validation inputs and checker protocol.

<a id="release--package-owned-configuration-form"></a>

A publisher can expose package settings in the Web package inspector by including `package_config` in the verified release. Its `descriptor` and `template` are package-relative files, each bound by its SHA-256 in the release manifest. IsOS returns the verified descriptor through `GET /api/isos/v1/packages/config?id=<id>&version=<version>`; the Web client renders its fields without package-specific UI code. The descriptor supplies the English and Chinese section and field labels, descriptions, and optional notes. Put package-specific wording and limits here, then publish a new exact version when they change. An already installed version retains its original verified descriptor.

The JSON descriptor has `contract:"isos.package-config@v1"`, `schema_version:"0.1.0"`, and `sections[]`. Each section has a unique `id` (`package`, `host`, or `services.<instance>`), bilingual `label` and `description`, and `fields[]`. Each field has a unique slug `name`, `type` (`string`, `integer`, `boolean`, `directory`, `file`, or `enum`), `required`, bilingual `label` and `description`, and optional bilingual `note`. An integer field may declare `min` and `max`; the form uses them as input bounds and IsOS validates them when saving. At runtime, a `default` can fill an initially empty form input. Owners use the actual value from the verified TOML template or saved configuration. File and directory values must be absolute; selected services require existing paths of the declared kind. Runtime services and their environment templates may refer only to declared configuration fields.

An optional draft checker uses descriptor schema `0.2.0` and a `check` object with a package-relative `entrypoint` and its `sha256`. The manager verifies and runs a self-contained native executable in a Linux bubblewrap sandbox. It receives one bounded JSON request (`protocol:"isos.package-check@v1"`, exact `package`, `scope:"draft"`, empty `services` and `config`) on stdin. Return one JSON object with `status` (`ok` or `error`), a plain-text `message` and optional JSON Pointer `path` into the submitted config, then exit zero. The sandbox exposes only the executable and the request. The request limit is 1 MiB and the result limit is 8 KiB. This explicit check reports the draft outcome.

A checker reports rejection for a valid request by returning `status:"error"` and exiting zero. The manager returns `package_check_timeout` when the subprocess misses its 10-second execution deadline, `package_check_invalid_reply` for an oversized or invalid result, `package_check_process_failed` for an unsuccessful exit, and `package_check_unavailable` when IsOS cannot prepare, start or supervise the subprocess. Other failures can use `package_check_failed`. Check and Apply share these codes. Execution diagnostics omit checker output and host paths.

Rust checker authors can pass their check function to `isos_node_sdk::package_check::serve_stdio`. The SDK reads one request, validates the version and framing, and writes a bounded reply. A callback returns a `Reply` with `Status::Error` for a completed configuration rejection. Build a self-contained executable for the package target.

When Apply selects a package with a checker, the request uses `scope:"selection"`, the saved `config`, and sorted service instance IDs in `services`. Both scopes use the same result schema. A package may be selected without services, in which case the selection request contains an empty service list.

**Declared checker files.** Use descriptor schema `0.3.0` and add a nonempty `check.inputs` array to the same executable declaration. For example, `{"id":"intrinsics","section":"host","field":"intrinsics_file"}` refers to the declared `file` field `host.intrinsics_file`. A declaration can also point to a file field in one exact `services.<instance>` section. IDs and field references are unique. IDs may contain up to 64 lowercase ASCII letters, digits, hyphens and underscores. Leave each declared path blank or absent in the package template and field default. The operator supplies the absolute path in local configuration.

The manager uses protocol `isos.package-check@v2` for this descriptor. It adds an `inputs` object mapping each active ID to `{"path":"/inputs/<id>","sha256":"<64 lowercase hex digits>"}`. The exact package identity includes `uuid` when verified. Host inputs apply to both scopes. Draft Check includes declared inputs from configured service sections. Selection Check includes declared inputs from the selected service instances. Read the sandbox path from `inputs`. Each active file must be regular, with a non-symlink final component. IsOS captures immutable bytes and exposes each snapshot read-only, with a maximum of 16 declarations, 8 MiB per file and 32 MiB in total. A missing, unsafe or oversized input fails Check before the package process starts.

The manager includes active input IDs and byte hashes in the selection Check and applied generation. After editing a file in place, Apply checks the changed inputs before Run. The Rust helper accepts both request versions. Packages using descriptor schema `0.2.0` continue to receive the original request and have no file mounts.

**C++ checker.** Include `isos_package_check.hpp` and its companion `isos_node_json.hpp` from the C++ scaffold's `sdk/` directory, or use the same headers from the [SDK source](../../../eos/lib/node/include/isos_package_check.hpp). Link a self-contained C++17 executable for the release target, for example with `c++ -std=c++17 -static -I sdk check.cpp -o check`. Return the status from `isos::package_check::serve_stdio(check)` as the program's exit status. The callback receives a `const Request&` and returns a `Reply` with `Status::Ok` or `Status::Error`, a message, and an optional field pointer. Use `request.at("/host/field")` to inspect a value as JSON.

**Python checker.** Use descriptor schema `0.4.0`. Set `check.entrypoint` to the package-relative Python script, keep its SHA-256 in `check.sha256`, and declare `check.python.root` plus `check.python.files[]` entries with `path` and `sha256`. Paths in this array are relative to the runtime root. Include `bin/python3.12` and the standard-library ZIP `lib/python312.zip`. Use an uncompressed ZIP for a runtime that only includes the base interpreter and pure Python standard library. For a dynamically linked runtime include the loader at `lib/loader.so` and the required shared libraries under `lib/` by their linker names. Include any required CPython extension modules under `lib/python3.12/lib-dynload/`. The verified runtime is limited to 128 files and 64 MiB. The package script receives v2, including an empty `inputs` object if there are no active file inputs.

To use the optional [Python helper](../../../ei/lib/node/package_check.py), place it at `isos_package_check.py` inside the verified runtime member `lib/checker.zip`. Put any other pure Python checker modules in that ZIP. Only the package's verified script, declared runtime files, and declared input snapshots enter the sandbox. The checker uses that packaged interpreter in either a source or installed IsOS deployment.

```python
from isos_package_check import Reply, Request, serve_stdio

def check(request: Request) -> Reply:
    width = request.config.get("services", {}).get("camera", {}).get("width")
    if width is not None and width % 32:
        return Reply("error", "Width must be divisible by 32", "/services/camera/width")
    return Reply("ok", "Camera configuration accepted")

if __name__ == "__main__":
    serve_stdio(check)
```

An optional `setup` object may name a verified package-relative executable for interactive CLI configuration. It declares a `service` matching a `services.<instance>` section, `entrypoint`, bilingual `prompt`, and `outputs` naming declared host file or directory fields. When any output path is missing, `isos pkg configure <pin> --service <instance>` asks before running the helper. The helper receives a deployment-local data directory and an output JSON path, then writes only the declared absolute paths; IsOS checks their kinds and presents the populated TOML in the editor before saving. Declining keeps manual configuration available. Noninteractive configuration and the Web form do not execute helpers.

For a bounded string selector, declare `"type":"enum"` and a nonempty `options` array of `{ "value": "stable-id", "label": { "en": "Display name", "cn": "显示名称" } }` objects. Values must be distinct, nonempty strings; labels must be nonempty in both languages. An enum cannot use numeric bounds, and its optional `default` must match an option. IsOS rejects any TOML value outside the declared options, including edits through the raw TOML view or CLI. The default initializes the form. The active value comes from the verified TOML template or saved configuration.

For example, a package can declare a `services.camera` integer field with `"name":"width"`, `"min":64`, `"max":2048`, bilingual labels and descriptions, and put `width = 1280` under `[services.camera]` in its template. The package owner still validates that value against its own camera implementation. The UI and IsOS do not assign camera semantics to the field. The [package configuration API][doc:interfaces.server.isos.packages-http-api] supports reading, validating, and revision-checked saving of this same generic form; configuration is stored per deployment and exact pin, separate from graph drafts. Saving changed configuration requires Apply before the next Run.

This small descriptor and template illustrate the file pair; the release manifest must bind their exact paths and digests:

```json
{
  "contract": "isos.package-config@v1",
  "schema_version": "0.1.0",
  "sections": [{"id": "package", "label": {"en": "Package", "cn": "软件包"}, "description": {"en": "Exact pin identity.", "cn": "精确版本标识。"}, "fields": [{"name": "id", "type": "string", "required": true, "label": {"en": "Package ID", "cn": "软件包标识"}, "description": {"en": "Must match the release ID.", "cn": "须与发行包标识一致。"}}]}, {"id": "services.camera", "label": {"en": "Camera service", "cn": "相机服务"}, "description": {"en": "Camera settings.", "cn": "相机设置。"}, "fields": [{"name": "width", "type": "integer", "required": true, "min": 64, "max": 2048, "label": {"en": "Width (px)", "cn": "宽度（像素）"}, "description": {"en": "Frame width.", "cn": "画面宽度。"}}]}]
}
```

```toml
[package]
id = "vendor/camera"

[services.camera]
width = 1280
```

<a id="doc-sdk-package-initialization"></a>

## Package initialization command

**Target design — not implemented.** Use `pkg init` to prepare the local prerequisites for an installed exact release before graph Check and Apply. Use `pkg new` to create a source checkout. Today, `pkg configure --service` can offer an existing package's verified setup helper.

### Command and approval

```sh
isos --profile PROFILE pkg init ID@RELEASE --service SERVICE --values local.toml
isos --profile PROFILE pkg init ID@RELEASE --service SERVICE --values local.toml --approve-plan SHA256
```

The first command previews the plan. The second approves that exact plan. `--profile` and `--deployment` use the usual package configuration scope. Omit `--values` to use the verified template and existing overrides. An explicit service selects its declared initialization steps and shared prerequisites. Without `--service`, prepare package-wide inputs. When a service choice is required, show the available service IDs. A package with no initialization work returns an empty plan and may proceed through ordinary configuration.

### What the package declares

| Requirement | Design |
| --- | --- |
| IsOS package dependency | Reuse the release's exact dependency pins and the installed or signed-source acquisition planner. Preview missing packages and their verified source. A dependency without a verified acquisition path blocks initialization. |
| External asset or runtime | Declare an identifier, trusted download location or local file input, expected byte size and SHA-256, and a package-owned destination. The manager verifies bytes before publishing them. |
| Local environment | Use typed configuration fields for interpreter, directory, and file requirements. The service maps these fields into its declared environment. A package can prepare an isolated environment inside deployment storage with an approved setup operation. System tools and global environment changes remain operator-managed prerequisites. |
| Configuration output | Declare the existing descriptor fields that setup may populate. Keep operator overrides unless the approved plan explicitly changes them. Use local TOML for operator values. |

The source entry can link a versioned JSON initialization declaration. The build binds it into the release so the manager can inspect the exact installed bytes before accepting a plan. The declaration selects package-wide steps or steps for named services and lists prerequisites in dependency order. A verified setup helper, when required, is an explicit plan action with declared inputs, outputs, and network access. It receives deployment-scoped storage and writes only to staging. Package-specific acquisition stays out of the CLI.

### Manager behavior

Preview reads the verified receipt and saved configuration and reports each action, download size, missing input, expected local destination, and configuration change. It does not download or execute the helper. The approval digest binds the deployment, exact package receipt, selected services, resolved inputs, declared asset identities, and current configuration revision. Apply the plan through the manager, so the CLI and any future Workbench entry use the same admission and locking path.

Recheck those inputs when executing an approved plan. Process prerequisites before dependents, install only through the existing verified acquisition path, and stage assets and environment outputs under the selected deployment. Validate outputs against the configuration descriptor, then publish them with the corresponding config revision. Preserve the prior configuration and prepared assets on failure. An identical completed retry reuses verified outputs. Changes to the receipt, inputs, or saved revision require a fresh preview.

Initialization prepares prerequisites and configuration only. Verify the resulting graph and configuration through Check and Apply, then use Run to start admitted services. Qualification should cover an offline plan, a verified download, an interrupted or rejected initialization, and an exact retry. Existing setup helpers remain available through `pkg configure` until initialization support is implemented.

<!-- doc-navigation:start -->
<details>
<summary>Folder: api/package</summary>

Browse documents and subfolders here.

- [Parent folder](../)
- Documents in this folder:
  - [Package payload bindings](bindings.md)
  - [Package contributions](contributions.md)
  - [Package release manifest](manifest.md)
  - [Minimal native release example](native-example.md)
  - [Source build and checked publication](qualification.md)
  - [Package scaffolds](scaffolds.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.isos.packages-http-api]: <../server/isos.md#doc-interfaces-server-isos-packages-http-api>
[doc:sdk.package]: <../../api.md#doc-api-packages>
[doc:sdk.package.configuration:zh]: <../../../docs_cn/api/package/configuration_cn.md>
<!-- doc-links:end -->
