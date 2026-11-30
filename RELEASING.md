# Releasing Sotto desktop

Releases are built by GitHub Actions (`.github/workflows/release.yml`) when you push a
version tag. Nothing is released on an ordinary push to main.

## Version numbers

Versions have four numbers: **MARKETING.BREAKING.FEATURE.FIX**, tagged with a leading
`v`. The first release is `v0.0.1.0`.

| Part | Bump it when | Example |
|---|---|---|
| MARKETING | You decide it's a new public version ("Sotto 1"). Reset the rest to 0. | `v1.0.0.0` |
| BREAKING | A change isn't compatible with older versions (protocol, storage or settings format). Reset FEATURE and FIX. | `v0.1.0.0` |
| FEATURE | There's a new user-visible feature. Reset FIX. | `v0.0.2.0` |
| FIX | It's only bug fixes. | `v0.0.1.1` |

While MARKETING is 0, releases are marked as pre-releases on GitHub.

### How the version reaches each platform

Some platforms only accept three numbers, so the build also uses a **platform
version**, `MARKETING.BREAKING.(FEATURE × 100 + FIX)`. For `v0.0.1.0` that is
`0.0.100`. It sorts in the same order as the tag.

| Where | What it shows |
|---|---|
| Settings → About, release title, file names | `0.0.1.0` |
| Windows `.exe` Properties (FileVersion and ProductVersion) | `0.0.1.0` (Windows allows four numbers) |
| macOS `CFBundleShortVersionString` (shown in Finder) | `0.0.1.0` |
| macOS `CFBundleVersion` (what macOS compares) | `0.0.100` |
| A future Windows installer's ProductVersion | `0.0.100` |
| `Cargo.toml` | Not used for releases; stays `0.0.0` |

The platform version caps each part. The release fails early with a clear error if a
tag goes past them: MARKETING and BREAKING up to 255, FEATURE up to 654, FIX up to 99.
`scripts/release-version.sh` does the checks and the mapping, and you can run it
locally:

```sh
scripts/release-version.sh v0.0.1.0
```

If Sotto ever ships through the Mac App Store, `CFBundleShortVersionString` will have
to change to three numbers, because the store requires that.

## Making a release

1. Make sure main has everything you want and CI is green.
2. Tag the commit on main and push the tag:
   ```sh
   git checkout main && git pull
   git tag v0.0.1.0
   git push origin v0.0.1.0
   ```
3. The Release workflow checks the tag and that its commit is on main. It builds all
   three platforms and publishes a GitHub Release with generated notes and these files:
   - `sotto-<version>-macos-universal.dmg` (Apple silicon and Intel, macOS 11+)
   - `sotto-<version>-windows-x86_64.zip` (portable `Sotto.exe`)
   - `sotto-<version>-linux-x86_64.tar.gz` (binary, menu entry and icon; run
     `./install.sh` inside it to add Sotto to your app launcher, or run
     `./sotto-desktop` directly)
   - `SHA256SUMS.txt`

If a build fails, nothing is published. Delete the tag (`git push --delete origin
v0.0.1.0`), fix the problem, and tag again.

Pull requests that change the release setup run the same builds as a dry run, with
version `0.0.0.0`, and publish nothing.

## Not done yet: code signing

Builds are unsigned (macOS gets an ad-hoc signature only). That means:

- **macOS:** Gatekeeper blocks the app the first time. Right-click Sotto → Open, then
  confirm. Fixing this needs an Apple Developer account, a Developer ID certificate and
  notarization in the workflow.
- **Windows:** SmartScreen shows "Windows protected your PC". Click More info → Run
  anyway. Fixing this needs a code-signing certificate.

Once those exist, add them as repository secrets and the workflow can sign and
notarize. A Windows `.msi` installer and a Linux AppImage can come at the same time.
