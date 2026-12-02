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

## Server key pins

The app trusts Sotto's hosted delivery server by its key, not by a certificate
authority. Each release carries exactly two pins in `PRODUCTION_PINS` (sotto-core,
`crates/core/src/net.rs`), next to `PRODUCTION_HOST`:

- the **live** key, which the server runs with, and
- the **backup** key, which stays offline on a flash drive and is never copied to a
  server, CI or cloud storage.

The app refuses the hosted server if it shows any other key. Both placeholders are
empty until hosting exists.

### Making the keys (once)

On your own machine (not a server, not CI, not a cloud session):

```sh
sotto-server keygen --out live-key
sotto-server keygen --out backup-key
```

Each prints a pin. Then:

1. Copy `live-key/tls-key.pem` and `live-key/kt-signing.key` into the server's
   `--data-dir`. The second signs the key log; the server keeps the log itself in
   `kt-log.jsonl` next to it. Back those two up together, continuously: a server
   that loses its log, or its log key, looks to every client exactly like a server
   rewriting history, and every client warns.
2. Move `backup-key/` to the flash drive and delete it from the machine. Keep the
   drive somewhere safe; a second copy in another place is a good idea.
3. Put both pins in `PRODUCTION_PINS` and the host in `PRODUCTION_HOST`, and release.

The pins are public; the `tls-key.pem` and `kt-signing.key` files are secret.

### Rotating (live key lost, leaked, or due for replacement)

1. Put the backup's `tls-key.pem` on the server and restart it. Every released app
   already trusts it, so nobody is locked out. Keep the server's existing
   `kt-signing.key` and `kt-log.jsonl`; don't use the backup's `kt-signing.key`, since
   a new log key makes every client warn. (If the log key itself leaked, an attacker
   could sign a forked log, but clients that compare heads with each other still
   catch the fork; replacing the log key is a separate, visible reset.)
2. On your own machine, make a new backup: `sotto-server keygen --out backup-key-2`,
   and move it to the flash drive.
3. Change `PRODUCTION_PINS` to the old backup (now live) and the new backup. Drop
   the retired key's pin. Release.
4. Apps older than that release still trust the new live key, but not the new
   backup. Before the next rotation, make sure people have updated, or ship the next
   rotation's backup pin early.

If the live key leaked, do steps 1 to 3 the same day: an attacker with the old key
can impersonate the server until the release that drops its pin is installed. That
still never exposes messages (they're end-to-end encrypted with MLS); it exposes the
metadata the server would see.

If both keys are lost, every installed app refuses the server until people install a
release with new pins. That's the reason the backup lives offline.
