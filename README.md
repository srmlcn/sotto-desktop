# sotto-desktop

The Sotto desktop app: a native [Slint](https://slint.dev) UI over
[`sotto-core`](https://github.com/srmlcn/sotto-core), written entirely in Rust. There is no
webview and no JavaScript toolchain. Sotto is end-to-end encrypted chat whose promise is
"we run the servers and we provably can't read anything."

## Status: milestone 1 (desktop shell + stubbed core)

Every planned screen exists and calls the real `sotto-core` API: Welcome (create or
restore an identity), Direct messages, Groups, Communities, Channels, Voice and video,
Files, Go live, Contacts, Devices, Settings and Project status.

Almost everything in the core is still a stub. When a screen loads data from an unbuilt
feature it shows an inline notice. When you press a button, an alert names the feature,
the call that was made and the milestone that delivers it. The dot next to each screen
in the sidebar is its status, and **Project status** lists every feature as Not started,
Stub, Working or Verified, read from the core itself.

![Project status](docs/project-status.png)
![A NotImplemented alert](docs/not-implemented-alert.png)

As milestones land, stubs in `sotto-core` are replaced behind the same signatures and
these screens start showing real data.

## How it fits together

```
ui/
  app.slint          # window, sidebar, alert dialog, screen switch
  state.slint        # AppState (data Rust fills in), Backend (callbacks the UI fires)
  common.slint       # cards, pills, notices, lists, theme colors
  screens/           # one file per screen
src/
  main.rs            # owns the Core, runs calls on Tokio, writes results back to AppState
  convert.rs         # sotto-core types -> UI structs (unit-tested)
```

The UI never calls the core directly. A button fires a `Backend` callback. `main.rs`
runs the matching `sotto-core` call off the UI thread and writes the result into
`AppState`. If the call fails, `main.rs` shows the error in the alert, or as an inline
notice when the call was loading a screen.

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

The UI uses Slint's Fluent style and follows the system light/dark setting.
