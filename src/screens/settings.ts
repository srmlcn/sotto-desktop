import { call, isNotImplemented, type Settings } from "../core";
import { action, appInfo, card, field, gapNotice, h, screenHeader, textInput, toggle } from "../ui";
import type { Screen } from "./types";

const DEFAULTS: Settings = { serverUrl: "", linkPreviews: false, alwaysRelayCalls: false };

export const settings: Screen = {
  id: "settings",
  title: "Settings",
  group: "Account",
  features: ["storage.local-db", "server.self-hosting", "storage.history-backup"],
  async render(root) {
    let current = DEFAULTS;
    let gap: HTMLElement | null = null;
    try {
      current = await call<Settings>("settings");
    } catch (e) {
      // Not built yet: show defaults, and say these aren't your saved settings.
      if (isNotImplemented(e)) gap = gapNotice(e);
    }
    const server = textInput("https://your-server.example", current.serverUrl);
    const [previewsRow, previews] = toggle("Link previews (fetched by your device, never by a server)", current.linkPreviews);
    const [relayRow, relay] = toggle("Always relay calls (hides your IP from the other person)", current.alwaysRelayCalls);
    const username = textInput("Optional username");
    const backupPath = textInput("/path/to/backup.sotto");
    const version = h("p", { class: "muted" });

    root.append(
      screenHeader("Settings", "Stored only in the encrypted database on this device."),
      gap ?? "",
      h(
        "div",
        { class: "grid2" },
        card(
          "Privacy",
          previewsRow,
          relayRow,
          action("Save", () => call("update_settings", { settings: { ...current, linkPreviews: previews.checked, alwaysRelayCalls: relay.checked } }), { kind: "primary" }),
        ),
        card(
          "Server",
          field("Server URL", server, "Self-host and point the app at your own server."),
          action("Use this server", () => call("set_server_url", { url: server.value }), { kind: "primary" }),
        ),
        card(
          "Username",
          field("Username", username, "Registered in the public key log. Leave empty to stay key-only."),
          action("Save username", () => call("set_username", { username: username.value.trim() || null }), { kind: "primary" }),
        ),
        card(
          "History backup",
          field("Backup file", backupPath, "Encrypted with a key only your devices hold."),
          h(
            "div",
            { class: "row" },
            action("Export", () => call("export_history_backup", { path: backupPath.value }), { kind: "primary" }),
            action("Import", () => call("import_history_backup", { path: backupPath.value })),
          ),
        ),
        card("Security", h("p", { class: "muted" }, "Lock the local database until the next biometric or PIN unlock."), action("Lock now", () => call("lock"), { kind: "danger" })),
        card("About", version),
      ),
    );
    appInfo().then((i) => (version.textContent = `Sotto ${i.appVersion}, sotto-core ${i.coreVersion}`)).catch(() => (version.textContent = "Version unavailable"));
  },
};
