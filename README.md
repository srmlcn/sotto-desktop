# sotto-desktop

The Sotto desktop app: a native [Slint](https://slint.dev) UI over
[`sotto-core`](https://github.com/srmlcn/sotto-core), written entirely in Rust. There is no
webview and no JavaScript toolchain. Sotto is end-to-end encrypted chat whose promise is
"we run the servers and we provably can't read anything."

## Status: milestone 5 (friends and groups)

Friends, group chats, and a server that can't tell who sent what.

- **Friends only.** Home → Friends → type `@name` → **Send friend request**. The request
  carries no text; they see it under Friend requests and can **Accept** or **Decline**
  (declining is silent, they aren't told). Only friends can message each other, so a
  stranger can't reach you. You can send 20 requests a day, and one person can receive
  50 a day.
- **Group chats of up to 10 people.** Press **+** next to Direct messages and list two or
  more friends to start a group. Anyone in a group can rename it or add a friend of
  theirs from the group card (👥 in the chat header). Nobody can remove anyone; you can
  only leave yourself. An 11th person is refused.
- **Sealed sender.** Messages, receipts and group changes go to the server with no sign-in
  and no sender. Each device hands its friends and group mates a delivery token inside
  the encrypted conversation, and the server only checks that token. Friend requests are
  the one thing sent signed in, so the server can rate-limit them; the debug view counts
  both kinds.
- **Offline catch-up.** Someone who was offline while people joined, left or renamed the
  group gets every change and message in order when they come back.

![Friend requests](docs/friends-requests.png)
![Starting a group](docs/group-new.png)
![A group chat](docs/group-chat.png)
![The group card](docs/group-card.png)

## Milestone 4: key transparency

Usernames and a public key log. Every device key and every username goes into an
append-only log on the server, and the app checks the server's answers against it
instead of trusting them. If the server swaps someone's key, rewrites the log, or
shows you a different log than the people you talk to, you see a warning.

- **Pick a username** after creating or restoring an account: 3 to 32 letters, digits,
  `_` or `.`, unique ignoring case. Change it in Settings → My account; your old name
  stays reserved for you for 30 days.
- **Find people by username**: Home → Friends → type `@name`. The answer comes
  with a proof from the log, so the server can't hand you a fake key for them. An
  account ID still works in "Find or start a conversation".
- **Contact card**: click a friend to see your **safety number**. Compare it with
  theirs in person or on a call; if it matches, press **Numbers match** to mark them
  verified.
- **Settings → Safety checks** runs four checks in the background and on demand: the
  log only grows, your account has only your devices and your username, each
  contact's keys are in the log, and the log follows its rules (replayed entry by
  entry). Once one catches the server, the rest are skipped.
- **Warnings**: if a check catches the server, a Safety warning explains what it saw.
  From then on lookups on that server are refused, and conversations you already have
  keep working, end to end encrypted. A new device on a contact's account shows up as a
  note in your conversation with them.

![Pick a username](docs/kt-pick-username.png)
![A contact's safety number](docs/kt-safety-number.png)
![Safety checks](docs/kt-safety-checks.png)
![The server rewrote its log and gave @bob to someone else: caught](docs/kt-caught-warning.png)
![Safety checks after the catch](docs/kt-safety-checks-caught.png)

To see a warning yourself, run the two-account setup below, give both a username and
message each other, then quit the server, delete `kt-log.jsonl` from its data folder
(the server forgets its log, as a lying server would), start it again, claim the other
person's username from a third account, and press **Run checks now**.

## Milestone 3: encrypted DMs

Direct messages are real: end-to-end encrypted with MLS, carried over QUIC by a
[`sotto-server`](https://github.com/srmlcn/sotto-server) you run locally, and kept on
your computer in an encrypted database.

- **Delivery status** under each of your messages: **Sent** (the server has it),
  **Delivered** (their device decrypted it and sent back an encrypted receipt), or
  **Not delivered** with a **Retry** button (the server couldn't be reached, or no
  receipt came within 30 days).
- The user panel shows whether you're **Online** or offline.
- The server never sees text: its debug view shows only ciphertext, with no sender.

![Alice's side](docs/dm-alice.png)
![Bob's side](docs/dm-bob.png)
![The server's debug view: one queued message, ciphertext only](docs/server-debug-view.png)

### Try it with two accounts on one computer

```sh
# 1. The server (from a sotto-server checkout)
cargo run --release -p sotto-server -- --debug-view

# 2. Two copies of the app, each with its own data
SOTTO_DATA_DIR=/tmp/sotto-alice cargo run --release
SOTTO_DATA_DIR=/tmp/sotto-bob   cargo run --release
```

Create an account in each window, give each a username, then in one window go Home →
Friends, type the other's username and send a friend request; accept it in the other
window, then open the DM. Open
<http://127.0.0.1:8787/debug> to see what the server holds; quit the recipient's
window first to watch a message wait there.

The app talks to `sotto://127.0.0.1:8787` by default, over QUIC, which is always
encrypted (TLS 1.3). A server on this machine is trusted the first time and pinned from
then on; if its key changes (say you deleted `sotto-server-data/`), the app refuses it
and shows the new pin. Settings → Server changes the address. For a server elsewhere,
add its pin (printed at server startup): `sotto://host:8787#<pin>`.

![A server whose key changed is refused](docs/server-key-changed.png)

## Milestone 2: identity

Accounts are real. There is no sign-up form, phone number or email: your account is a
key pair made on your computer.

- **Create**: pick a passphrase for this device, save the 24-word recovery phrase (shown
  in uppercase; Copy puts it on the clipboard and clears it after 2 minutes if it's
  still there), then type or paste the whole phrase back. Case and spacing don't
  matter. Nothing is saved until it matches.
- **Unlock**: the app opens locked and asks for the passphrase. Settings → My account has
  Lock and "Remove from this device".
- **Restore**: enter the 24 words on any computer to get the same account (same account
  ID and safety number) back, with a new key for that device. "Forgot your passphrase?"
  on the unlock screen removes the local copy and goes straight to restore.
- **Look around first** opens the app without an account. Settings → My account has a
  button to create or restore one later.

Keys are sealed with your passphrase (Argon2id) for now. Touch ID and Windows Hello
unlock are next. Data lives in `~/Library/Application Support/Sotto` (macOS),
`%APPDATA%\Sotto` (Windows) or `$XDG_DATA_HOME/sotto` (Linux). Set `SOTTO_DATA_DIR`
to run a second instance with its own account.

![Saving the recovery phrase](docs/onboarding-phrase.png)
![Checking the copy](docs/onboarding-check.png)
![Unlocking](docs/onboarding-unlock.png)

## Milestone 1: desktop shell

The app has the layout people expect from a community chat app: a rail of communities
on the left, a list of channels or direct messages beside it, the open conversation in
the middle, and your account at the bottom. Communities hold text channels and voice
channels. Files are shared from the chat composer, and screen sharing happens inside a
voice channel or a DM call. Settings open as an overlay.

Almost everything in the core is still a stub. When a view loads data from an unbuilt
feature it shows an inline notice. When you press a button, an alert names the feature,
the call that was made and the milestone that delivers it.

### The built-in Sotto community

The first community in the rail is Sotto's own. It runs locally, needs no account, and
everything in it is generated from the core's feature registry, so it always matches
what the app can actually do.

- **#welcome**, **#whats-new**, **#roadmap** and **#verify-us** are read-only
  announcement channels: what Sotto promises, what shipped, what's next, and how each
  trust claim will be checkable.
- **#direct-messages**, **#groups**, **#file-sharing** and the **lounge** and **stage**
  voice channels are locked previews of features that aren't live yet. Each one pitches
  the feature, and "Try it anyway" makes the real call so you see where it stands. A
  channel unlocks on its own once its feature is marked Working in `sotto-core`.

![The Sotto community](docs/sotto-community.png)
![A locked channel after "Try it anyway"](docs/locked-channel-alert.png)

As milestones land, stubs in `sotto-core` are replaced behind the same signatures and
these views start showing real data.

## How it fits together

```
ui/
  app.slint          # window: onboarding or the shell, overlays, alert dialog
  state.slint        # AppState (data Rust fills in), Backend (callbacks the UI fires)
  common.slint       # theme colors, buttons, pills, avatars, notices, lists
  onboarding.slint   # full-window welcome: create, restore or unlock
  shell/             # rail, sidebar, chat, voice channel and friends views
  overlays/          # settings and the small dialogs (new community, attach, go live...)
src/
  main.rs            # owns the Core, runs calls on Tokio, writes results back to AppState
  showcase.rs        # the built-in Sotto community's channels and posts (unit-tested)
  convert.rs         # sotto-core types -> UI structs (unit-tested)
```

The UI never calls the core directly. A button fires a `Backend` callback. `main.rs`
runs the matching `sotto-core` call off the UI thread and writes the result into
`AppState`. If the call fails, `main.rs` shows the error in the alert, or as an inline
notice when the call was loading a view.

`sotto-core` is a git dependency pinned to a commit in `Cargo.toml`. Bump the `rev`
when the core changes.

## Develop

Prerequisites: Rust (rustup installs the toolchain pinned in `rust-toolchain.toml`).
On Linux, also install `libfontconfig-dev` and `libxkbcommon-dev` (Debian/Ubuntu names).
macOS and Windows need nothing extra.

```sh
cargo run              # run the app
cargo test             # unit tests
cargo build --release  # optimized binary
```

Releases are built from version tags such as `v0.1.0`. See [RELEASING.md](RELEASING.md)
for the version scheme and steps.

The UI uses Slint's Fluent style and follows the system light/dark setting.
