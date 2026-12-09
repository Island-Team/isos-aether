"""Serve exact catalog requests over a loopback CONNECT/TLS fixture.

The caller supplies an isolated network namespace and a fixture-only CA. This
listener terminates the single permitted tunnel itself without forwarding it.
"""

import argparse
import hashlib
import json
import re
import socket
import socketserver
import ssl
import subprocess
import sys
import tempfile
from pathlib import Path

HOST = "www.os-island.com"
AUTHORITY = f"{HOST}:443"
REQUEST_TIMEOUT = 5
MAX_HEADER_BYTES = 16_384
MAX_BODY_BYTES = 4 * 1024 * 1024
SUBMISSIONS = "/api/packages/v2/submissions"
PREFLIGHT = f"{SUBMISSIONS}/preflight"
REFRESH = "/api/auth/refresh"
EXPIRED = "offline-fixture-expired"
REFRESH_TOKEN = "offline-fixture-refresh"
RENEWED = "offline-fixture-renewed"
ROTATED = "offline-fixture-rotated"
PACKAGE_PATH = re.compile(
    r"/api/packages/v2/packages/[A-Za-z0-9][A-Za-z0-9._-]*/"
    r"[A-Za-z0-9][A-Za-z0-9._-]*/releases/0\.2\.(?:0|[1-9][0-9]*)"
)


def read_request(stream):
    """Read one bounded HTTP/1.1 request head from its body stream."""
    first = stream.readline(MAX_HEADER_BYTES + 1)
    if not first.endswith(b"\r\n") or len(first) > MAX_HEADER_BYTES:
        raise ValueError("invalid HTTP request line")
    parts = first[:-2].decode("ascii").split(" ")
    if len(parts) != 3 or parts[2] != "HTTP/1.1":
        raise ValueError("invalid HTTP request line")
    headers = {}
    budget = MAX_HEADER_BYTES - len(first)
    while budget:
        line = stream.readline(budget + 1)
        if len(line) > budget or not line.endswith(b"\r\n"):
            break
        if line == b"\r\n":
            return parts[0], parts[1], headers
        name, separator, value = line[:-2].decode("ascii").partition(":")
        name = name.lower()
        if not separator or not re.fullmatch(r"[a-z0-9-]+", name) or name in headers:
            raise ValueError("invalid or repeated HTTP header")
        headers[name] = value.strip()
        budget -= len(line)
    raise ValueError("incomplete HTTP request head")


def empty_request(headers):
    return (
        "transfer-encoding" not in headers and headers.get("content-length", "0") == "0"
    )


def unique_fields(pairs):
    fields = {}
    for key, value in pairs:
        if key in fields:
            raise ValueError("duplicate JSON field")
        fields[key] = value
    return fields


def invalid_constant(_name):
    raise ValueError("nonfinite JSON constant")


def parse_json(body):
    return json.loads(
        body.decode("utf-8"),
        object_pairs_hook=unique_fields,
        parse_constant=invalid_constant,
    )


def canonical_json(value):
    return json.dumps(
        value,
        ensure_ascii=False,
        allow_nan=False,
        sort_keys=True,
        separators=(",", ":"),
    ).encode("utf-8")


def read_json_body(stream, headers):
    length = headers.get("content-length", "")
    if (
        "transfer-encoding" in headers
        or headers.get("content-type") != "application/json"
        or not re.fullmatch(r"[1-9][0-9]{0,6}", length)
        or int(length) > MAX_BODY_BYTES
    ):
        raise ValueError("missing or invalid JSON body framing")
    size = int(length)
    body = stream.read(size)
    if len(body) != size:
        raise ValueError("truncated JSON body")
    return parse_json(body)


def reply(connection, status, body=b""):
    head = (
        f"HTTP/1.1 {status}\r\nContent-Type: application/json\r\n"
        f"Content-Length: {len(body)}\r\nConnection: close\r\n\r\n"
    )
    connection.sendall(head.encode("ascii") + body)


class CatalogHandler(socketserver.BaseRequestHandler):
    def handle(self):
        connection = self.request
        connection.settimeout(REQUEST_TIMEOUT)
        try:
            with connection.makefile("rb") as stream:
                method, target, headers = read_request(stream)
            if (
                method != "CONNECT"
                or target != AUTHORITY
                or headers.get("host") not in {None, AUTHORITY}
                or not empty_request(headers)
            ):
                reply(connection, "403 Forbidden")
                return
            self.server.record(f"CONNECT {target}")
            connection.sendall(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            with (
                self.server.context.wrap_socket(
                    connection, server_side=True
                ) as secured,
                secured.makefile("rb") as stream,
            ):
                method, target, headers = read_request(stream)
                status, body = self.server.respond(method, target, headers, stream)
                reply(
                    secured, status, canonical_json(body) if body is not None else b""
                )
        except (OSError, ValueError) as error:
            print(
                f"catalog fixture rejected exchange: {type(error).__name__}",
                file=sys.stderr,
            )


class CatalogServer(socketserver.TCPServer):
    address_family = socket.AF_INET

    def __init__(self, context, release_path, log, manifest_path, attempt_path):
        self.context = context
        self.release_path = release_path
        self.log = log
        self.manifest_path = manifest_path
        self.attempt_path = attempt_path
        self.outcome = None
        self.expected_preflight = None
        self.expected_submission = None
        self.manifest_digest = None
        self.stage = "idle"
        super().__init__(("127.0.0.1", 0), CatalogHandler)

    def record(self, event):
        with self.log.open("a", encoding="ascii") as output:
            output.write(f"{event}\n")

    def stage_manifest(self):
        with self.manifest_path.open("rb") as manifest_stream:
            data = manifest_stream.read(MAX_BODY_BYTES + 1)
        if len(data) > MAX_BODY_BYTES:
            raise ValueError("fixture manifest exceeds the body limit")
        manifest = parse_json(data)
        keys = ("id", "version", "source_url", "release_url")
        if not isinstance(manifest, dict) or not all(
            isinstance(manifest.get(key), str) and manifest[key] for key in keys
        ):
            raise ValueError("fixture manifest is missing release identity")
        if manifest.get("schema_version") != "0.2.4":
            raise ValueError("fixture publication requires package manifest schema 0.2.4")
        if (
            self.release_path
            != f"/api/packages/v2/packages/{manifest['id']}/releases/{manifest['version']}"
        ):
            raise ValueError("fixture manifest differs from the exact release path")
        submission = {
            "package_id": manifest["id"],
            "version": manifest["version"],
            "source_url": manifest["source_url"],
            "release_url": manifest["release_url"],
            "manifest": manifest,
        }
        self.manifest_digest = hashlib.sha256(canonical_json(manifest)).hexdigest()
        self.expected_preflight = canonical_json({"manifest": manifest})
        self.expected_submission = canonical_json(submission)

    def begin_attempt(self):
        if self.attempt_path is None:
            return
        with self.attempt_path.open("rb") as source:
            data = source.read(1025)
        if len(data) > 1024:
            raise ValueError("fixture attempt exceeds its size limit")
        attempt = parse_json(data)
        if (
            not isinstance(attempt, dict)
            or set(attempt) != {"outcome", "refresh"}
            or attempt["outcome"] not in ("ready", "denied", "missing")
            or type(attempt["refresh"]) is not bool
        ):
            raise ValueError("invalid checked publication fixture attempt")
        self.stage_manifest()
        self.outcome = attempt["outcome"]
        self.stage = "initial" if attempt["refresh"] else "renewed"

    def preflight(self, headers, body):
        bearer = headers.get("authorization")
        initial = self.stage == "initial" and bearer == f"Bearer {EXPIRED}"
        retry = self.stage == "renewed" and bearer == f"Bearer {RENEWED}"
        if not (initial or retry):
            return "403 Forbidden", None
        if canonical_json(body) != self.expected_preflight:
            return "403 Forbidden", None
        if initial:
            self.record(f"POST {PREFLIGHT} expired {self.manifest_digest}")
            self.stage = "expired"
            return "401 Unauthorized", {
                "success": False,
                "error": {"code": "token_expired", "message": "fixture token expired"},
            }
        self.record(f"POST {PREFLIGHT} {self.outcome} {self.manifest_digest}")
        self.stage = self.outcome
        if self.outcome == "denied":
            return "403 Forbidden", {
                "success": False,
                "error": {
                    "code": "PACKAGE_LINEAGE_DENIED",
                    "message": "register the package lineage before publication",
                },
            }
        if self.outcome == "missing":
            return "404 Not Found", None
        return "200 OK", {"success": True, "data": {"status": "ready"}}

    def submit(self, headers, body):
        if (
            self.stage != "ready"
            or headers.get("authorization") != f"Bearer {RENEWED}"
            or canonical_json(body) != self.expected_submission
        ):
            return "403 Forbidden", None
        self.record(f"POST {SUBMISSIONS} approved {self.manifest_digest}")
        self.stage = "submitted"
        return "200 OK", {"success": True, "data": {"status": "approved"}}

    def refresh(self, headers, body):
        if (
            self.stage != "expired"
            or "authorization" in headers
            or body != {"refresh_token": REFRESH_TOKEN}
        ):
            return "403 Forbidden", None
        self.record(f"POST {REFRESH}")
        self.stage = "renewed"
        return "200 OK", {
            "success": True,
            "data": {
                "access_token": RENEWED,
                "refresh_token": ROTATED,
                "user": {
                    "id": "offline-fixture",
                    "username": "offline-fixture",
                    "email": None,
                    "role": "developer",
                },
            },
        }

    def respond(self, method, target, headers, stream):
        if headers.get("host") not in {HOST, AUTHORITY}:
            return "403 Forbidden", None
        if method == "GET":
            if (
                target != self.release_path
                or "authorization" in headers
                or not empty_request(headers)
            ):
                return "403 Forbidden", None
            try:
                self.begin_attempt()
            except (OSError, ValueError):
                return "400 Bad Request", None
            self.record(f"GET {target}")
            return "404 Not Found", {
                "success": False,
                "error": {"code": "PACKAGE_NOT_FOUND", "message": "package release not found"},
            }
        if method != "POST" or self.manifest_path is None:
            return "405 Method Not Allowed", None
        if target not in {PREFLIGHT, SUBMISSIONS, REFRESH}:
            return "403 Forbidden", None
        try:
            body = read_json_body(stream, headers)
            if target == REFRESH:
                return self.refresh(headers, body)
            if target == PREFLIGHT:
                return self.preflight(headers, body)
            return self.submit(headers, body)
        except ValueError:
            return "400 Bad Request", None


def check_sni(_connection, name, _context):
    if name != HOST:
        return ssl.ALERT_DESCRIPTION_UNRECOGNIZED_NAME
    return None


def openssl(*arguments):
    subprocess.run(
        ["openssl", *arguments],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        timeout=15,
    )


def create_certificates(state):
    """Return a fixture leaf and key and keep its CA public certificate."""
    state.mkdir(mode=0o700)
    ca = state / "ca.pem"
    leaf = state / "leaf.pem"
    key = state / "leaf.key"
    with tempfile.TemporaryDirectory(dir=state) as directory:
        scratch = Path(directory)
        ca_key = scratch / "ca.key"
        csr = scratch / "leaf.csr"
        extensions = scratch / "leaf.ext"
        extensions.write_text(
            "basicConstraints=critical,CA:FALSE\n"
            "keyUsage=critical,digitalSignature,keyEncipherment\n"
            "extendedKeyUsage=serverAuth\n"
            f"subjectAltName=DNS:{HOST}\n",
            encoding="ascii",
        )
        openssl(
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-sha256",
            "-days",
            "1",
            "-subj",
            "/CN=IsOS Offline Fixture CA",
            "-addext",
            "basicConstraints=critical,CA:TRUE,pathlen:0",
            "-addext",
            "keyUsage=critical,keyCertSign,cRLSign",
            "-keyout",
            ca_key,
            "-out",
            ca,
        )
        openssl(
            "req",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-sha256",
            "-subj",
            f"/CN={HOST}",
            "-keyout",
            key,
            "-out",
            csr,
        )
        openssl(
            "x509",
            "-req",
            "-in",
            csr,
            "-CA",
            ca,
            "-CAkey",
            ca_key,
            "-set_serial",
            "1",
            "-sha256",
            "-days",
            "1",
            "-extfile",
            extensions,
            "-out",
            leaf,
        )
    return leaf, key


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cert", type=Path)
    parser.add_argument("--key", type=Path)
    parser.add_argument(
        "--state", type=Path, help="new private directory for fixture TLS files"
    )
    parser.add_argument("--release-path", required=True)
    parser.add_argument("--log", required=True, type=Path)
    parser.add_argument(
        "--expected-manifest",
        type=Path,
        help="exact checked release.json for authenticated submission",
    )
    parser.add_argument(
        "--attempt", type=Path, help="current authenticated fixture scenario"
    )
    args = parser.parse_args()
    if (args.expected_manifest is None) != (args.attempt is None):
        parser.error("--expected-manifest and --attempt must be supplied together")
    if len(args.release_path) > 1024 or not PACKAGE_PATH.fullmatch(args.release_path):
        parser.error("--release-path must select an exact fixture release")
    if args.state is not None:
        if args.cert is not None or args.key is not None:
            parser.error("--state cannot be combined with --cert or --key")
        try:
            cert, key = create_certificates(args.state)
        except (OSError, subprocess.SubprocessError) as error:
            parser.error(
                f"could not prepare fixture TLS certificates: {type(error).__name__}"
            )
    elif args.cert is not None and args.key is not None:
        cert, key = args.cert, args.key
    else:
        parser.error("supply --state or both --cert and --key")
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.minimum_version = ssl.TLSVersion.TLSv1_2
    context.set_alpn_protocols(["http/1.1"])
    context.sni_callback = check_sni
    context.load_cert_chain(cert, key)
    with CatalogServer(
        context, args.release_path, args.log, args.expected_manifest, args.attempt
    ) as server:
        print(server.server_address[1], flush=True)
        server.serve_forever()


if __name__ == "__main__":
    main()
