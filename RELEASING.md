# Releasing Sotto desktop

Releases are built by GitHub Actions (`.github/workflows/release.yml`) when you push a
version tag. Nothing is released on an ordinary push to main.

## Version numbers

Sotto uses [semantic versioning](https://semver.org): **MAJOR.MINOR.PATCH**, tagged
with a leading `v`. The version lives in one place, `version` in `Cargo.toml`, and the
release tag must match it. The first release is `v0.1.0`.

Before 1.0:

| Change | Bump | Example |
|---|---|---|
| Breaking (protocol, storage or settings format) | MINOR | `0.1.3` → `0.2.0` |
| New feature | MINOR | `0.1.3` → `0.2.0` |
| Bug fixes only | PATCH | `0.1.3` → `0.1.4` |

`1.0.0` is the public launch. After that, breaking changes bump MAJOR, features bump
MINOR and fixes bump PATCH.

While MAJOR is 0, releases are marked as pre-releases on GitHub.

The same version appears everywhere: Settings → About, the release title and file
names, the Windows `.exe` properties, and the macOS bundle. A future Windows installer
(`.msi`) caps versions at 255.255.65535, so the release check rejects anything larger.

## Making a release

1. Bump `version` in `Cargo.toml` (and run `cargo build` so `Cargo.lock` updates) in a
   PR, and merge it.
2. Tag that commit on main and push the tag:
   ```sh
   git checkout main && git pull
   git tag v0.1.0
   git push origin v0.1.0
   ```
3. The Release workflow checks the tag's format, that it matches `Cargo.toml`, and that
   its commit is on main. You can run the same check locally with
   `scripts/release-version.sh v0.1.0`. It then builds all three platforms and
   publishes a GitHub Release with generated notes and these files:
   - `sotto-<version>-macos-universal.dmg` (Apple silicon and Intel, macOS 11+)
   - `sotto-<version>-windows-x86_64.zip` (portable `Sotto.exe`)
   - `sotto-<version>-linux-x86_64.tar.gz` (binary, menu entry and icon; run
     `./install.sh` inside it to add Sotto to your app launcher, or run
     `./sotto-desktop` directly)
   - `SHA256SUMS.txt`

If a build fails, nothing is published. Delete the tag (`git push --delete origin
v0.1.0`), fix the problem, and tag again.

Pull requests that change the release setup run the same builds as a dry run and
publish nothing.

## Not done yet: code signing

Builds are unsigned (macOS gets an ad-hoc signature only). That means:

- **macOS:** Gatekeeper blocks the app the first time. Right-click Sotto → Open, then
  confirm. Fixing this needs an Apple Developer account, a Developer ID certificate and
  notarization in the workflow.
- **Windows:** SmartScreen shows "Windows protected your PC". Click More info → Run
  anyway. Fixing this needs a code-signing certificate.

Once those exist, add them as repository secrets and the workflow can sign and
notarize. A Windows `.msi` installer and a Linux AppImage can come at the same time.
