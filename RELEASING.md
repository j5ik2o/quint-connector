# Releasing

This document describes how a release works, what the owner must set up once, and
what cannot be undone. The first release was 0.1.0, on 2026-12-23. It has packages
for Java and C#, and the programs.

## What a release contains

| Package | Where | Content |
| ------- | ----- | ------- |
| `io.github.j5ik2o:quint-connector` | GitHub Packages, Maven | Library for drivers |
| `io.github.j5ik2o:quint-connector-junit` | GitHub Packages, Maven | JUnit helper. Depends on the other two. |
| `io.github.j5ik2o:quint-connector-cli` | GitHub Packages, Maven | The `quint-connector` program for all platforms |
| `QuintConnector` | GitHub Packages, NuGet | Library for drivers |
| `QuintConnector.Xunit` | GitHub Packages, NuGet | xUnit helper. Depends on the other two. |
| `QuintConnector.Cli` | GitHub Packages, NuGet | The `quint-connector` program for all platforms |
| `quint-connector-<version>-<platform>` | GitHub Release | An archive for each platform, and `SHA256SUMS` |

The packages for Java and C# are not on Maven Central or nuget.org.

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

## Set up once

Only the owner can do these steps. The first one is done.

1. **The environment `release`.** In the settings of the GitHub repository,
   create an environment with this exact name:
   - Required reviewers: the owner. If the owner is the only maintainer, leave
     "Prevent self-review" off.
   - Deployment branches: only `main`.
   - Do not allow administrators to bypass the rules.

   It needs no secrets and no variables. The workflow uses its own
   `GITHUB_TOKEN`, and only the job that uploads the packages may write packages.
2. **Optional: signatures of the operating systems.** The programs have no
   Apple notarization and no Authenticode signature. Build tools do not mark the
   files that they download, so tests run without them. Someone who downloads an
   archive with a browser gets a warning on macOS and Windows. Both signatures
   need a paid certificate.

## Make a release

1. In a pull request, write the new version into all files:

   ```
   release/version.py 0.2.0
   ```

   Update the table in `SECURITY.md`. Check that no package has the version yet.
   This needs a login of `gh` with the scope `read:packages`:

   ```
   release/check-unpublished.sh "$(release/version.py)"
   ```

   Merge the pull request only when you are ready to publish. From then on, the
   READMEs and the samples name a version that nobody can download before step 5.
2. Start the workflow [Release](.github/workflows/release.yml) on `main` with
   the version, and without "publish". This is a dry run. It builds the
   packages, tries the quick start on every platform, and keeps the packages as
   an artifact of the run for 90 days. Look at them.
3. Start the workflow again, with "publish". It builds and tests everything once
   more, and then waits for an approval.
4. Approve the first deployment. It attests the origin of all packages, and
   creates a **draft** of the GitHub Release. Look at the draft.
5. Approve the second deployment. It uploads the Maven packages, and then the
   NuGet packages. **The Maven packages are public at once.** Until this
   approval, you can still reject the release.
6. If a NuGet package is new, [check that it is public](#check-that-a-new-nuget-package-is-public).
7. Publish the draft of the GitHub Release. GitHub creates the tag
   `v<version>` at that moment.
8. In a new project, use the published packages as the READMEs describe. Do it
   with a token of `read:packages`, and once in GitHub Actions in another
   repository.

A push, a merge, or a tag never publishes. The workflow has no such trigger, and
its first job stops if the environment is missing, has no reviewer, has no
branch policy, or lets administrators bypass the rules. That check
matters: GitHub creates a missing environment without any protection as soon as
a job names it.

### If a release stops halfway

If no deployment was approved yet, nothing is published. Use "Re-run failed jobs",
or start a new run.

Otherwise, use "Re-run failed jobs" in the same run, and approve again. It takes the same
files again. GitHub permits this
[for 30 days, and up to 50 times](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs).
What then happens to a package depends on what is already there:

| State in GitHub Packages | What the job does |
| ------------------------ | ----------------- |
| The version is missing | It uploads the package. |
| A Maven version is complete, with the same content | It skips the package. |
| A Maven version lacks a file, or has other content | It stops. Delete that version of that package, and run the job again. |
| A NuGet version exists | `dotnet nuget push --skip-duplicate` skips it. A NuGet package is one file, so it cannot be half there. |

The documentation of GitHub does not say what the registries answer to a second
upload of the same version. For Maven, the job therefore looks before it uploads,
and never uploads over a file. For NuGet, it relies on the answer 409, which the
NuGet client takes as a duplicate. With any other answer the job fails.

If the first job failed after it created the draft on GitHub, delete the draft
before you run it again.

Never start a new run for a version that is partly published. A new build has
other bytes. The first job refuses it as soon as one of the packages has the
version. If the first run cannot be completed, release a new version.

## Who can see and use the packages

| | Maven | NuGet |
| - | ----- | ----- |
| Belongs to | [This repository](https://docs.github.com/en/packages/learn-github-packages/about-permissions-for-github-packages#permissions-for-repository-scoped-packages) | [The account `j5ik2o`](https://docs.github.com/en/packages/learn-github-packages/about-permissions-for-github-packages#granular-permissions-for-userorganization-scoped-packages) |
| Visibility at the first upload | That of the repository, so **public** | [Private](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-nuget-registry#publishing-a-package), says the documentation. But all three packages were **public** right after the upload of 0.1.0. |
| Connection to this repository | From the URL of the upload | From `RepositoryUrl` in `adapters/csharp/Directory.Build.props`. `release/check_packages.py` checks it in every package. |

Everyone needs a token to download, also for a public package. The
[README](README.md#java-and-c-github-packages) tells users how.

### Check that a new NuGet package is public

Visibility is a setting of each package, not of a version, so this is only for a
package with a new name. Nobody else can restore a private package. The packages
of 0.1.0 were public without any action, but the documentation says otherwise, so
check it:

1. Open the package from the tab
   [Packages](https://github.com/j5ik2o?tab=packages&ecosystem=nuget) of the profile,
   and then "Package settings".
2. Check that the package is connected to `j5ik2o/quint-connector`, and inherits
   the access from it. Otherwise the next release cannot upload.
3. If the package is private, only the owner can change that. Under "Danger Zone",
   choose "Change visibility", then "Public", and confirm with the name of the
   package. **A public package can never become private again.**

## What cannot be undone

| Step | Consequence |
| ---- | ----------- |
| Uploading the packages | See below. Others can have downloaded them. |
| Making a NuGet package public | It cannot become private again. |
| Attestations | They are in the public log of Sigstore forever, with the name of the repository, the workflow, and the commit. This happens after the first approval. |
| The tag | It can be deleted, but others can have fetched it. Never move it. |

GitHub Packages permits more than other registries, with
[these conditions](https://docs.github.com/en/packages/learn-github-packages/deleting-and-restoring-a-package):

- An administrator can delete a public version until it has more than 5,000
  downloads. A whole package can be deleted if none of its versions has more.
  After that, only the support of GitHub can do it.
- A deleted version can be restored for 30 days, if nobody has used its name and
  version for a new package.
- That condition implies that a deleted version can be uploaded again. The
  documentation does not say so directly, and we have not tried it.

Delete a version only to complete a release that stopped halfway, or to withdraw
something harmful. Do not replace a version that others can have. Their caches
and lock files keep the old content, and NuGet then fails with a wrong hash.
A mistake after the release needs a new version.

## Try it without publishing

CI does this for every pull request that touches the packages, in the workflow
[Packages](.github/workflows/packages.yml). Other pull requests skip it to save
time, so do not make its checks required while it has a path filter. GitHub
would wait for them forever. The upload goes to a small server on the same
computer, which wants a login and refuses to replace a file. These are the same
steps by hand:

```
release/pack.sh <programs> <output>
release/try-publish.sh <output> "$(release/version.py)"
release/quick-start/run.sh <output> "$(release/version.py)"
```

`<programs>` has the five programs, as the comment in `release/pack.sh` shows.
Download them as artifacts of a CI run.

These parts run only in a real release, because a dry run would leave a trace
outside: the upload to GitHub Packages, the attestations, and the draft of the
GitHub Release. They worked for 0.1.0. A second upload after a failure has never
run against GitHub.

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
