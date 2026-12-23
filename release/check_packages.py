#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0 OR MIT
"""Check the output of release/pack.sh: nothing is missing, and nothing differs.

release/check_packages.py <output> <version>
"""

import sys
import tarfile
import xml.etree.ElementTree as ElementTree
import zipfile
from pathlib import Path

GROUP = "io/github/j5ik2o"
MAVEN = ["quint-connector", "quint-connector-cli", "quint-connector-junit"]
REPOSITORY = "https://github.com/j5ik2o/quint-connector"
NUGET = ["QuintConnector", "QuintConnector.Cli", "QuintConnector.Xunit"]
OWN_LICENSES = {"LICENSE-APACHE", "LICENSE-MIT"}


def fail(message: str) -> None:
    sys.exit(f"check_packages.py: {message}")


def read_zip(path: Path) -> dict[str, bytes]:
    with zipfile.ZipFile(path) as archive:
        return {name: archive.read(name) for name in archive.namelist() if not name.endswith("/")}


def read_tar(path: Path) -> dict[str, bytes]:
    with tarfile.open(path) as archive:
        files = [member for member in archive.getmembers() if member.isfile()]
        for member in files:
            if member.name.endswith("/quint-connector") and not member.mode & 0o100:
                fail(f"{path.name}: {member.name} is not executable")
        return {member.name: archive.extractfile(member).read() for member in files}


def require(path: Path, content: dict[str, bytes], expected: dict[str, bytes]) -> None:
    for name, data in expected.items():
        if content.get(name) != data:
            fail(f"{path.name}: {name} is missing or differs from the bundle")


def check_pom(path: Path) -> None:
    names = {"m": "http://maven.apache.org/POM/4.0.0"}
    pom = ElementTree.parse(path).getroot()
    required = ["name", "description", "url", "licenses/m:license/m:name", "licenses/m:license/m:url"]
    required += ["developers/m:developer/m:name", "scm/m:connection", "scm/m:developerConnection", "scm/m:url"]
    for element in required:
        if not (pom.findtext(f"m:{element}", namespaces=names) or "").strip():
            fail(f"{path.name} has no {element.replace('m:', '')}")


def check_nuspec(package: str, content: dict[str, bytes]) -> None:
    """GitHub Packages connects a NuGet package to the repository that it names."""
    nuspec = ElementTree.fromstring(content[f"{package}.nuspec"])
    repository = nuspec.find("{*}metadata/{*}repository")
    if repository is None or repository.get("url") != REPOSITORY:
        fail(f"{package}.nuspec does not name the repository {REPOSITORY}")


def main() -> None:
    output, version = Path(sys.argv[1]), sys.argv[2]
    bundle = output / "bundle"
    programs = {p.relative_to(bundle / "programs").as_posix(): p.read_bytes() for p in bundle.glob("programs/*/*")}
    licenses = {p.name: p.read_bytes() for p in bundle.glob("licenses/*")}
    own = {name: data for name, data in licenses.items() if name in OWN_LICENSES}
    if len(programs) != 5 or len(licenses) != 5 or set(own) != OWN_LICENSES or not all(licenses.values()):
        fail(f"the bundle is not complete: {sorted(programs)}, {sorted(licenses)}")

    for artifact in MAVEN:
        directory = output / "maven" / GROUP / artifact / version
        check_pom(directory / f"{artifact}-{version}.pom")
        for suffix in ["", "-sources", "-javadoc"]:
            jar = directory / f"{artifact}-{version}{suffix}.jar"
            content = read_zip(jar)
            require(jar, content, {f"META-INF/{name}": data for name, data in own.items()})
            if artifact == "quint-connector-cli" and suffix == "":
                require(jar, content, {f"META-INF/{name}": data for name, data in licenses.items()})
                require(jar, content, {f"META-INF/quint-connector/{name}": data for name, data in programs.items()})

    for package in NUGET:
        file = output / "nuget" / f"{package}.{version}.nupkg"
        content = read_zip(file)
        require(file, content, own)
        check_nuspec(package, content)
        if "README.md" not in content:
            fail(f"{file.name} has no README.md")
        if package == "QuintConnector.Cli":
            require(file, content, {f"licenses/{name}": data for name, data in licenses.items()})
            require(file, content, {f"runtimes/{name.replace('/', '/native/')}": d for name, d in programs.items()})

    for program, data in programs.items():
        platform, program_name = program.split("/")
        name = f"quint-connector-{version}-{platform}"
        zipped = platform.startswith("win")
        file = output / "archives" / f"{name}{'.zip' if zipped else '.tar.gz'}"
        content = read_zip(file) if zipped else read_tar(file)
        require(file, content, {f"{name}/{license_name}": text for license_name, text in licenses.items()})
        require(file, content, {f"{name}/{program_name}": data})
    print(f"The packages of version {version} are complete.")


main()
