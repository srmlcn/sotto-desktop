import { call, type Device, type KeystoreKind, type LinkCode, type Profile } from "../core";
import { action, card, field, h, load, screenHeader, textInput } from "../ui";
import type { Screen } from "./types";

const KEYSTORE: Record<KeystoreKind, string> = {
  secureEnclave: "Secure Enclave",
  tpm: "TPM 2.0",
  strongBox: "StrongBox",
  passphrase: "Passphrase only (weakest)",
};

export const devices: Screen = {
  id: "devices",
  title: "Devices",
  group: "Account",
  features: ["identity.multi-device", "identity.anonymous"],
  render(root) {
    const list = h("div", { class: "list" });
    const me = h("div");
    const linkOut = h("div");
    const code = textInput("Code from your other device");
    root.append(
      screenHeader("Devices", "Each device is its own member in every conversation, and your contacts see when you add one."),
      card("Your identity", me),
      h(
        "div",
        { class: "grid2" },
        card("Linked devices", list),
        h(
          "div",
          { class: "stack" },
          card(
            "Link a new device",
            h("p", { class: "muted" }, "Show a code here and enter it on the new device."),
            action("Show link code", () => call<LinkCode>("start_device_link"), {
              kind: "primary",
              onOk: (v) => linkOut.replaceChildren(h("p", { class: "code" }, (v as LinkCode).code)),
            }),
            linkOut,
          ),
          card("Join an existing identity", field("Link code", code), action("Link this device", () => call("complete_device_link", { code: code.value }), { kind: "primary" })),
        ),
      ),
    );
    void load(
      me,
      () => call<Profile>("profile"),
      (p) => [
        h("p", null, p.username ? `@${p.username}` : "No username"),
        h("p", { class: "muted" }, "Safety number"),
        h("p", { class: "code" }, p.safetyNumber),
      ],
      "No identity yet.",
    );
    void load(
      list,
      () => call<Device[]>("devices"),
      (ds) =>
        ds.map((d) =>
          h(
            "div",
            { class: "list-item" },
            h("span", null, d.name, d.thisDevice ? h("span", { class: "muted" }, " (this device)") : null),
            h("span", { class: "muted" }, KEYSTORE[d.keystore]),
            d.thisDevice ? null : action("Revoke", () => call("revoke_device", { device: d.id }), { kind: "danger" }),
          ),
        ),
      "No linked devices.",
    );
  },
};
