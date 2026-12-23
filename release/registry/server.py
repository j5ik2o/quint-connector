#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""A local server that takes packages as GitHub Packages does, for release/try-publish.sh.

release/registry/server.py <directory> <user> <token>

It prints its port. It wants the login for every request, and refuses to
replace a file of a version with 409. It knows nothing about visibility.
"""

import base64
import io
import json
import re
import sys
import zipfile
from email.parser import BytesParser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(sys.argv[1]).resolve()
LOGIN = "Basic " + base64.b64encode(f"{sys.argv[2]}:{sys.argv[3]}".encode()).decode()


class Handler(BaseHTTPRequestHandler):
    # Maven asks before it sends a file, and waits a second if a server of HTTP/1.0 does not reply.
    protocol_version = "HTTP/1.1"

    def answer(self, status: int, body: bytes = b"") -> None:
        self.send_response(status)
        if status == 401:
            self.send_header("WWW-Authenticate", 'Basic realm="packages"')
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def file(self) -> Path | None:
        path = (ROOT / self.path.lstrip("/")).resolve()
        return path if path.is_relative_to(ROOT) else None

    def do_GET(self) -> None:
        if self.headers["Authorization"] != LOGIN:
            return self.answer(401)
        url = f"http://{self.headers['Host']}"
        if self.path == "/nuget/index.json":
            resources = [
                {"@id": f"{url}/nuget/upload", "@type": "PackagePublish/2.0.0"},
                {"@id": f"{url}/nuget/download", "@type": "PackageBaseAddress/3.0.0"},
            ]
            return self.answer(200, json.dumps({"version": "3.0.0", "resources": resources}).encode())
        path = self.file()
        if path and path.is_file():
            return self.answer(200, path.read_bytes())
        if path and path.name == "index.json" and path.parent.is_dir():
            versions = sorted(child.name for child in path.parent.iterdir())
            return self.answer(200, json.dumps({"versions": versions}).encode())
        self.answer(404)

    def do_PUT(self) -> None:
        # NuGet sends chunks, Maven sends a length.
        if self.headers["Transfer-Encoding"] == "chunked":
            body = b""
            while size := int(self.rfile.readline(), 16):
                body += self.rfile.read(size)
                self.rfile.readline()
            self.rfile.readline()
        else:
            body = self.rfile.read(int(self.headers["Content-Length"]))
        if self.headers["Authorization"] != LOGIN:
            return self.answer(401)
        path = self.file()
        if self.path.rstrip("/") == "/nuget/upload":
            head = f"Content-Type: {self.headers['Content-Type']}\r\n\r\n".encode()
            body = BytesParser().parsebytes(head + body).get_payload()[0].get_payload(decode=True)
            with zipfile.ZipFile(io.BytesIO(body)) as package:
                nuspec = package.read(next(n for n in package.namelist() if n.endswith(".nuspec"))).decode()
            name, version = (re.search(rf"<{tag}>(.+?)</{tag}>", nuspec)[1].lower() for tag in ("id", "version"))
            path = ROOT / "nuget/download" / name / version / f"{name}.{version}.nupkg"
        if path is None:
            return self.answer(400)
        if path.exists() and not path.name.startswith("maven-metadata.xml"):
            return self.answer(409)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(body)
        self.answer(201)


server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
print(server.server_port, flush=True)
server.serve_forever()
