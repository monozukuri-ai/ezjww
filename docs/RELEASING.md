# Preparing and publishing a release

Creating or merging a release preparation PR does not publish packages.
The [changelog](../CHANGELOG.md) and
[extension guide](WRITER_EXTENSIONS.md) describe the writer additions. The
[0.4 migration guide](MIGRATING_0_4.md) still applies when upgrading from 0.3.x.

## Local qualification

Use Rust, uv, Python 3.11+ with `maturin`/`pip`, Node.js 22.12+ and pnpm 9.15.1.
The distributed Python package continues to support Python 3.9+; only the release
tooling requires `tomllib` from Python 3.11+.

Set the next version with one command (replace `0.6.2` with the intended version):

```sh
python scripts/bump-version.py 0.6.2
```

The source of truth is `[workspace.package].version` in the root `Cargo.toml`.
All Rust packages [inherit it](https://doc.rust-lang.org/cargo/reference/workspaces.html#the-package-table)
with `version.workspace = true`; Maturin reads it for Python through
[`dynamic = ["version"]`](https://www.maturin.rs/metadata.html#dynamic-metadata).
The command updates the workspace
version and npm metadata, regenerates Cargo/uv locks without requesting dependency
upgrades, and checks consistency. uv records the editable package with a dynamic
version, so `uv.lock` no longer duplicates the release number. Use `--offline`
when dependencies are already cached. If a step fails, the command restores the
four files it can modify, including any edits present before it ran. It does not
commit, create tags or publish packages.

Review the resulting diff, update the changelog, then qualify the release:

```sh
python scripts/check-release.py
cargo test --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo fmt --all --check
python scripts/jwc/check_corpus.py
python scripts/jww/check_fixtures.py
maturin build --release --locked --out dist
python scripts/check-wheel.py --wheel-dir dist --report wheel-verification.json
maturin sdist --out sdist
python scripts/check-sdist.py --archive sdist/*.tar.gz --report sdist-verification.json
```

Run package tests/typechecks, browser build, web-WASM and cross-language checks
as in [CI](../.github/workflows/ci.yml). From `packages/ezjww`, pack the npm archive
with `pnpm pack --pack-destination ../../dist`; from the repository root verify it:

```sh
node scripts/check-npm-package.mjs --archive dist/ezjww-*.tgz --report npm-verification.json
```

Use fresh output directories so a previous artifact cannot be selected. The
wheel/npm probes install offline into new temporary directories and exercise
JWW creation/readback, exact mixed-drawing bytes, existing JWW/JWC reading and DXF
conversion. The sdist check validates its payload and embedded template, extracts
outside the checkout, builds with the archived lockfile and runs the archived
wheel probe in another clean environment. Rust/build tools and their dependency
caches are still required; this is not a claim of a fully offline source build.

The sdist uses Maturin's [Git generator](https://www.maturin.rs/config.html), so
create it from a Git checkout with the intended files tracked. This preserves
both Cargo workspace members and the shared lockfile. The default Cargo generator
omitted the WASM member but retained its lock entries in this project, causing
`--locked` builds from the archive to fail. The sdist gate checks the complete
workspace and builds without rewriting the lockfile.

## Release workflow

The [release workflow](../.github/workflows/release.yml) has two modes:

- **Run workflow / `workflow_dispatch`:** build and qualify all artifacts, upload
  them and their JSON reports, and skip both publish jobs. Use this on the
  preparation branch to inspect Linux x86_64/aarch64, Windows and macOS wheels,
  sdist and npm output. Leave `sign_windows` off for a credential-free run.
- **Push `vX.Y.Z`:** require the tag to match Python, all Cargo packages, npm and
  Cargo lockfile versions; build and qualify every distribution; then publish
  the exact archives from that run. Both registries wait for all build jobs to pass.

The publish jobs verify every archive's SHA-256 against its qualification report.
npm publishes the tested `.tgz` with lifecycle scripts disabled, so `prepack`
cannot create a different WASM binary during publication. Python publishes the
tested four platform wheels (Linux x86_64 and aarch64, Windows, macOS) and sdist.
OIDC permission is limited to the two publish jobs. The existing PyPI token
configuration and npm Trusted Publisher
account configuration must be available when publishing; branch verification
does not validate registry credentials. Registry uploads are separate operations,
so failure at one registry does not roll back the other.

Before a release tag, finalize the changelog date, run `scripts/bump-version.py`
for the intended version, and pass the branch workflow. The final tag push is the
publishing action. Afterward, check both registries and installed-package behavior separately;
successful builds or a merged PR alone do not establish publication.

CI's Windows reader/package checks do not run Jw_cad. Retain the Wine/Windows
distinction and known native limitations in [the compatibility report](JWW_COMPATIBILITY.md).

## Windows signing

**Enrollment is required.** Until `WINDOWS_SIGNING=signpath` is set, tags
retain the unsigned release path and emit a warning. A signing request that
fails, times out or returns an invalid signature stops both publish jobs.

1. Review the [Foundation requirements](https://signpath.org/terms), confirm
   the roles in the [code signing policy](WINDOWS_SIGNING.md#code-signing-policy)
   and require MFA for everyone involved. [Apply for OSS signing](https://signpath.org/apply).
   Update the policy status and link it from release pages after acceptance.
2. Connect the `ezjww` project to this repository with the
   [SignPath GitHub integration](https://docs.signpath.io/trusted-build-systems/github).
   Use GitHub-hosted builds and restrict requests to `.github/workflows/release.yml`
   on reviewed `v*` tags and `main` for rehearsals. Configure the
   `release-signing` policy with manual approval and timestamping. Import
   [windows-core.xml](../.github/signpath/windows-core.xml) as artifact
   configuration `windows-core`.
3. Create a [GitHub environment](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments)
   named `windows-signing`. Restrict access to the `main` branch and `v*` tags.
   Set its variable `SIGNPATH_ORGANIZATION_ID` and its environment secret
   `SIGNPATH_API_TOKEN`. Use a submitter token with no approval rights.
   Keep approval in SignPath. No private signing key belongs in GitHub.
4. Run **release** from `main` with `sign_windows` enabled. This sends a real
   request without publishing. Check the commit, version and extension before
   approving in SignPath within one hour. Download `distributions-windows`
   and run the Windows 11 check below.
5. After a successful rehearsal set the repository variable
   `WINDOWS_SIGNING` to `signpath` for tags. Keep it set for subsequent releases.
   Confirm the signer and the installed extension again after publication.

The Windows job stages only `ezjww/_core.pyd` as `_core.dll` for the PE signer.
Its original filename and Cargo version remain in the version resource. The job
checks that the signed bytes match the build except for Authenticode fields,
rebuilds the wheel's `RECORD`, then verifies the embedded signature, publisher
and timestamp on the packaged `.pyd` before the isolated installation test.
The bundle and publish jobs match the wheel, packaged module and imported
extension hashes against `windows-verification.json`. The temporary CI
certificate is never trusted or used for release artifacts.

### Check the signed wheel on Windows 11

Use a Windows 11 client with [Smart App Control in enforcement mode](https://learn.microsoft.com/en-us/windows/apps/develop/smart-app-control/test-your-app-with-smart-app-control),
PowerShell 7 and x64 CPython 3.13. Extract the Windows artifact to a fresh
`windows-dist` directory in the matching checkout, then run in PowerShell.

```powershell
$policies = (CiTool.exe -lp -json | ConvertFrom-Json).Policies
$sac = $policies | Where-Object { $_.FriendlyName -eq 'VerifiedAndReputableDesktop' -and $_.IsEnforced -eq 'True' }
if (-not $sac) { throw 'Smart App Control enforcement is required' }
$wheel = Get-Item .\windows-dist\*.whl
$report = Get-Content .\windows-dist\windows-verification.json -Raw | ConvertFrom-Json
if ((Get-FileHash $wheel.FullName -Algorithm SHA256).Hash -ne $report.wheel_sha256) { throw 'Wheel mismatch' }
python scripts/check-wheel.py --wheel $wheel.FullName --require-windows-signature --report windows-sac-check.json
if ($LASTEXITCODE -ne 0) { throw 'Windows wheel verification failed' }
```

Record the Windows build, active policy and wheel digest with the result.
An ordinary Windows Server CI pass cannot establish the Windows 11 policy
decision. See [blocked imports](WINDOWS_SIGNING.md) if the check fails.
