# sotto-desktop

The Sotto desktop app: a Tauri 2 shell over
[`sotto-core`](https://github.com/srmlcn/sotto-core). Sotto is end-to-end encrypted chat
whose promise is "we run the servers and we provably can't read anything."

## Status: milestone 1 (desktop shell + stubbed core)

Every planned screen exists and calls the real `sotto-core` API: Welcome (create or
restore an identity), Direct messages, Groups, Communities, Channels, Voice and video,
Files, Go live, Contacts, Devices, Settings and Project status.

Almost everything in the core is still a stub. When a screen loads data from an unbuilt
feature it shows an inline notice, and when you press a button it shows an alert naming
the feature, the call that was made and the milestone that delivers it. The sidebar dot
next to each screen is its status, and **Project status** lists every feature as
Not started, Stub, Working or Verified, read from the core itself.

![Project status](docs/project-status.png)
![A NotImplemented alert](docs/not-implemented-alert.png)

As milestones land, stubs in `sotto-core` are replaced behind the same signatures. The
commands in `src-tauri/src/commands.rs` forward one-to-one to the core and hold no
logic, so the UI doesn't need rewiring.

## Layout

```
src/                 # TypeScript UI, no framework
  core.ts            # typed wrappers over the Tauri commands + mirrored core types
  ui.ts              # DOM helpers, alerts, NotImplemented notices
  screens/           # one file per screen
src-tauri/
  src/commands.rs    # one command per sotto-core method, pass-through only
  src/lib.rs         # owns the Core, registers commands
  tauri.conf.json    # strict CSP, frozen prototypes
```

`sotto-core` is a git dependency pinned to a commit in `src-tauri/Cargo.toml`. Bump the
`rev` when the core changes.

## Develop

Prerequisites: Rust (toolchain pinned in `rust-toolchain.toml`), Node 22, and the
[Tauri system dependencies](https://v2.tauri.app/start/prerequisites/) for your OS.

```sh
npm install
npm run tauri dev      # run the app
npm run tauri build    # release bundle
```

Opening `npm run dev` in a plain browser shows the UI with a warning, since there is
no core to call outside Tauri.
