# Releasing

Nothing has been published yet. This document describes how a release works,
what the owner must set up once, and what cannot be undone.

## What a release contains

| Package | Where | Content |
| ------- | ----- | ------- |
| `io.github.j5ik2o:quint-connector` | Maven Central | Library for drivers |
| `io.github.j5ik2o:quint-connector-junit` | Maven Central | JUnit helper. Depends on the other two. |
| `io.github.j5ik2o:quint-connector-cli` | Maven Central | The `quint-connector` program for all platforms |
| `QuintConnector` | NuGet | Library for drivers |
| `QuintConnector.Xunit` | NuGet | xUnit helper. Depends on the other two. |
| `QuintConnector.Cli` | NuGet | The `quint-connector` program for all platforms |
| `quint-connector-<version>-<platform>` | GitHub Release | An archive for each platform, and `SHA256SUMS` |

All of them, the Rust crates, and the adapters for the other languages have one
version. The helpers start only a program of their own version. They ask the
program with `--version`, so the answer does not depend on a file name.

| Platform | How the program is built |
| -------- | ------------------------ |
| `linux-x64`, `linux-arm64` | Linked statically with musl. It needs no glibc, and also runs on Alpine. |
| `osx-x64`, `osx-arm64` | Built on macOS. It has only the ad hoc signature of the linker. |
| `win-x64` | Linked statically with the C runtime, so it needs no Visual C++ Redistributable. |

One package holds the program for all platforms, about 2 MB. Neither Maven nor
NuGet selects a dependency by operating system unless the user configures it, so
separate packages would all be downloaded anyway.

### Licenses

Our code is under Apache-2.0 OR MIT. All crates in the program are available
under MIT. One of them also has data under Unicode-3.0. `release/about.toml` lists the
licenses that are accepted, and the build fails on any other one.

| File in the packages | Content |
| -------------------- | ------- |
| `LICENSE-APACHE`, `LICENSE-MIT` | Our licenses |
| `THIRD-PARTY-LICENSES.txt` | The crates. `cargo-about` generates it from `Cargo.lock`. |
| `RUST-LIBRARY-LICENSES.html` | The Rust standard library, from the toolchain that built the packages |
| `LINUX-RUNTIME-LICENSES.txt` | musl, LLVM libunwind, and the GCC start files in the program for Linux |

The last file is not generated. Check it when the Rust toolchain changes its C
runtime for musl.

## Before the first release

Only the owner can do these steps. None of them has been done.

1. **Decide the names.** On 2026-12-22, no package used the names in the table
   above. The Maven group `io.github.j5ik2o` already has other packages of the
   owner. Check the names again before the release:

   ```
   curl -o /dev/null -w '%{http_code}\n' https://repo1.maven.org/maven2/io/github/j5ik2o/quint-connector/
   curl -o /dev/null -w '%{http_code}\n' https://api.nuget.org/v3-flatcontainer/quintconnector/index.json
   ```

   `404` means that the name is free. A name can still be reserved without a
   package. Only the account pages show that.
2. **Maven Central.** Sign in at <https://central.sonatype.com>, and check that
   the namespace `io.github.j5ik2o` is verified for the account. Generate a user
   token there.
3. **A signing key.** Maven Central requires a GPG signature for every file. Use
   an existing key or create one with a passphrase. Publish the public key, for
   example on `keyserver.ubuntu.com`. Keep a backup and a revocation certificate
   offline.
4. **The environment `release`.** In the settings of the GitHub repository,
   create an environment with this exact name:
   - Required reviewers: the owner. If the owner is the only maintainer, leave
     "Prevent self-review" off.
   - Deployment branches: only `main`.
   - Do not allow administrators to bypass the rules.
   - Secrets: `CENTRAL_USERNAME` and `CENTRAL_PASSWORD` (the two parts of the
     user token), `MAVEN_SIGNING_KEY` (`gpg --armor --export-secret-keys <id>`),
     and `MAVEN_SIGNING_PASSPHRASE`.
   - Variable: `NUGET_USER`, the profile name at nuget.org, not the email address.

   Put the secrets into the environment, not into the repository. Then no job
   can read them without an approval.
5. **NuGet.** Create an account at <https://www.nuget.org> with two-factor
   authentication. Under "Trusted Publishing", add a policy: repository owner
   `j5ik2o`, repository `quint-connector`, workflow file `release.yml`,
   environment `release`. Its scope must allow new packages, because the names do
   not exist yet. No API key is stored. A new policy can be active for
   only 7 days until its first use. The page shows that, and can restart it.
6. **Optional: signatures of the operating systems.** The programs have no
   Apple notarization and no Authenticode signature. Build tools do not mark the
   files that they download, so tests run without them. Someone who downloads an
   archive with a browser gets a warning on macOS and Windows. Both signatures
   need a paid certificate.

## Make a release

1. In a pull request, write the new version into all files:

   ```
   release/version.py 0.2.0
   ```

   Replace the notes in the READMEs that say that nothing is published. Update
   the table in `SECURITY.md`. Merge the pull request.
2. Start the workflow [Release](.github/workflows/release.yml) on `main` with
   the version, and without "publish". This is a dry run. It builds the
   packages, tries the quick start on every platform, and keeps the packages as
   an artifact of the run for 90 days. Look at them.
3. Start the workflow again, with "publish". It builds and tests everything once
   more, and then waits for an approval.
4. Approve the first deployment. Two jobs start:
   - One signs the Maven packages and uploads them. Maven Central checks them,
     but does not publish them yet.
   - The other one attests the origin of all packages, and creates a **draft**
     of the GitHub Release.
5. At <https://central.sonatype.com/publishing/deployments>, look at the
   deployment. Drop it if something is wrong. Otherwise publish it. This is the
   first step that cannot be undone.
6. Approve the second deployment. The packages go to nuget.org. Until then, you
   can still reject it.
7. Publish the draft of the GitHub Release. GitHub creates the tag
   `v<version>` at that moment.
8. In a new project, run the quick start with the published packages.

A push, a merge, or a tag never publishes. The workflow has no such trigger, and
its first job stops if the environment is missing, has no reviewer, has no
branch policy, or lets administrators bypass the rules. That check
matters: GitHub creates a missing environment without any protection as soon as
a job names it.

### If a release stops halfway

Use "Re-run failed jobs" in the same run. It takes the same files again, and
`nuget push` skips the packages that nuget.org already has. GitHub permits this
for 30 days. A repeated upload to Maven Central creates a second deployment, so
drop the first one. Delete a draft on GitHub before you create it again.

Never start a new run for a version that is partly published. A new build has
other bytes. The first job refuses it as soon as a registry shows the version.
If the first run cannot be completed, release a new version.

## What cannot be undone

| Step | Consequence |
| ---- | ----------- |
| Publishing on Maven Central | A version can never be changed, deleted, or used again. |
| Pushing to nuget.org | A version can be hidden from the search ("unlisted"), but not deleted or used again. The first push also takes the name. |
| Attestations | They are in the public log of Sigstore forever, with the name of the repository, the workflow, and the commit. This happens after the first approval. |
| Publishing the public signing key | Key servers do not delete keys. A key can only be revoked. |
| The tag | It can be deleted, but others can have fetched it. Never move it. |

A mistake after the release needs a new version.

## Try it without publishing

CI does this for every pull request that touches the packages, in the workflow
[Packages](.github/workflows/packages.yml). Other pull requests skip it to save
time, so do not make its checks required while it has a path filter. GitHub
would wait for them forever. It uses a signing key that exists
only during the run. These are the same steps by hand:

```
release/pack.sh <programs> <output>
release/central-bundle.sh <output>/maven <archive.zip> --throwaway-key
release/quick-start/run.sh <output> "$(release/version.py)"
```

`<programs>` has the five programs, as the comment in `release/pack.sh` shows.
Download them as artifacts of a CI run.

These parts run for the first time in a real release, because a dry run would
leave a trace outside: the upload to Maven Central and its validation, the login
and the push to nuget.org, the attestations, and the draft of the GitHub Release.

## Other languages

These packages are not prepared. This is what each of them needs.

### TypeScript and JavaScript (npm)

- The package `@j5ik2o/quint-connector` has `"private": true`. Remove it. The
  owner needs the npm scope `@j5ik2o`.
- npm selects a package by platform. Publish one package for each platform with
  `os` and `cpu`, for example `@j5ik2o/quint-connector-linux-x64`, and name them
  in `optionalDependencies` with the exact version, as esbuild does. Do not set
  `libc`, because the program for Linux is static.
- The helper must look for that package before `PATH`, and check `--version`.
  Some users install without optional dependencies, so the message for a missing
  program must mention that.
- npm supports trusted publishing from GitHub Actions. A version can be
  unpublished only for a short time, and never used again.

### Dart and Flutter (pub.dev)

- `pubspec.yaml` has `publish_to: none`. Remove it. The name `quint_connector`
  was free on 2026-12-22.
- Dart has no packages for one platform. Either `quint_connector` holds all five
  programs, or a second package does. Dart can find files of a package with
  `Isolate.resolvePackageUri`, and the package cache may not keep the executable
  mode, so the helper has to copy the program first.
- pub.dev accepts automated publishing **only from a workflow that a tag
  started**, and only for a package that exists. The owner must publish the first
  version by hand. Later versions need a separate workflow with a tag trigger.
  Then a tag can start a release for Dart, and only the reviewer of the
  environment stops it. The alternative is to publish every version by hand.
- A version can be retracted for 7 days, but never deleted.

### C

- C has no common registry. The archives of the GitHub Release have the program.
  The library can become an archive of `adapters/c` that CMake gets with
  `FetchContent` and a checksum, or a port for vcpkg or Conan.
- `quint_connector_add_test` must take the program from `QUINT_CONNECTOR_CLI` or
  from a CMake variable, and check `--version`. A download during the
  configuration step needs the checksum from `SHA256SUMS`.

### Go

- Go has no registry to upload to. **Pushing a tag is the publication.** The
  module is in a subdirectory, so its tag needs the prefix of that directory:
  `adapters/go/v0.2.0`. The tag `v0.2.0` of the GitHub Release does not count.
- Push that tag from the released commit, after the program is published. The
  release workflow does not create it.
- `proxy.golang.org` keeps a version, and `sum.golang.org` its checksum, from the
  first time that someone asks for it. Both are permanent. A moved tag then breaks
  the checksum for everyone. A `retract` line in a later `go.mod` only warns
  users. The same is true for a commit without a tag: `go get` of a branch stores
  it there too. The READMEs therefore do not show that command.
- From version 2 on, the module path must end in `/v2`, also if nothing changed in
  the Go code. All packages share one version, so a release 2.0.0 of any of them
  needs this change in `go.mod`, in every import, and in the documentation.
- A module contains only the files under its directory. `adapters/go` therefore
  has its own license files, which pkg.go.dev needs to show the documentation.
- The module does not contain the program. Users install it from the GitHub
  Release or with Cargo, and the helper checks its version.
- In the READMEs, replace `go mod edit` with `go get` and the version. Remove the
  `replace` line from `examples/go/go.mod`, and commit the `go.sum` file. That is
  only possible after the tag exists, so it needs a second pull request.

### Rust (crates.io)

- The names `quint-connector`, `quint-connector-core`, and `quint-connector-cli`
  were free on 2026-12-22. `cli` and the library in `adapters/rust` depend on
  `core` by path, so that dependency also needs a version. Publish `core` first. A published version can be yanked, but not deleted.
