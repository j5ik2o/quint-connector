#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Keep the one version that the core, the program, and all packages share.

release/version.py          print the version, or fail if the files disagree
release/version.py 0.2.0    write a new version into all files
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# The rules of https://semver.org, which Cargo, npm, Go, and Dart enforce. A
# part that is only a number has no leading zero.
NUMBER = r"(?:0|[1-9][0-9]*)"
IDENTIFIER = rf"(?:[0-9]*[A-Za-z-][0-9A-Za-z-]*|{NUMBER})"
VERSION = rf"({NUMBER}\.{NUMBER}\.{NUMBER}(?:-{IDENTIFIER}(?:\.{IDENTIFIER})*)?)"

# File, and the text around each version. The text can occur more than once.
PLACES = [
    ("core/Cargo.toml", r'(?m)^version = "{}"'),
    ("cli/Cargo.toml", r'(?m)^version = "{}"'),
    ("adapters/rust/Cargo.toml", r'(?m)^version = "{}"'),
    ("Cargo.lock", r'name = "quint-connector(?:-\w+)?"\nversion = "{}"'),
    ("adapters/java/build.gradle.kts", r'\n  version = "{}"'),
    ("adapters/java/README.md", r"(?:quint-connector-junit:|<version>){}"),
    ("examples/java/build.gradle.kts", r"quint-connector-junit:{}"),
    ("examples/device-cloud/build.gradle.kts", r"quint-connector-junit:{}"),
    ("adapters/csharp/Directory.Build.props", r"<Version>{}</Version>"),
    ("adapters/csharp/README.md", r'"QuintConnector[.\w]*" Version="{}"'),
    ("examples/csharp/README.md", r'"QuintConnector[.\w]*" Version="{}"'),
    ("adapters/csharp/tests/QuintConnector.Tests/packages.lock.json", r'"QuintConnector[.\w]*": "\[{}, \)"'),
    ("adapters/csharp/tests/QuintConnector.Xunit.Tests/packages.lock.json", r'"QuintConnector[.\w]*": "\[{}, \)"'),
    ("examples/csharp/tests/Warehouse.Tests/packages.lock.json", r'"QuintConnector[.\w]*": "\[{}, \)"'),
    ("adapters/typescript/package.json", r'\n  "version": "{}"'),
    ("adapters/typescript/package-lock.json", r'"name": "@j5ik2o/quint-connector",\s+"version": "{}"'),
    ("adapters/typescript/README.md", r"j5ik2o-quint-connector-{}\.tgz"),
    ("examples/typescript/package-lock.json", r'"name": "@j5ik2o/quint-connector",\s+"version": "{}"'),
    ("examples/typescript/README.md", r"j5ik2o-quint-connector-{}\.tgz"),
    ("adapters/flutter/pubspec.yaml", r"(?m)^version: {}$"),
    ("adapters/go/quint/quint.go", r'\nconst version = "{}"'),
    ("adapters/go/README.md", r"adapters/go@v{}"),
    ("examples/go/go.mod", r"quint-connector/adapters/go v{}"),
    ("examples/flutter/pubspec.lock", r'path: "../../adapters/flutter"\n\s+relative: true\n\s+source: path\n\s+version: "{}"'),
]


def main() -> None:
    new = sys.argv[1] if len(sys.argv) > 1 else None
    if new is not None and not re.fullmatch(VERSION, new):
        sys.exit(f"{new} is not a version")
    found: dict[str, list[str]] = {}
    for name, place in PLACES:
        path = ROOT / name
        text = path.read_text(encoding="utf-8")
        matches = list(re.finditer(place.replace("{}", VERSION), text))
        if not matches:
            sys.exit(f"{name} has no version where release/version.py looks for it")
        for match in reversed(matches):
            found.setdefault(match[1], []).append(name)
            if new is not None:
                text = text[: match.start(1)] + new + text[match.end(1) :]
        if new is not None:
            path.write_text(text, encoding="utf-8", newline="\n")
    if new is None and len(found) > 1:
        sys.exit("The files disagree about the version:\n" + "\n".join(f"{v}: {', '.join(f)}" for v, f in found.items()))
    print(new or next(iter(found)))


main()
