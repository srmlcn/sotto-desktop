import { call, type IdentityState, type NewIdentity, type Profile } from "../core";
import { action, card, field, h, load, screenHeader, splitWords } from "../ui";
import type { Screen } from "./types";

const STATE_TEXT: Record<IdentityState, string> = {
  none: "No identity on this device yet.",
  locked: "Identity found. Unlock with biometrics or PIN.",
  unlocked: "Unlocked.",
};

function phraseView(words: string[]): HTMLElement {
  return h(
    "ol",
    { class: "phrase" },
    ...words.map((w) => h("li", null, w)),
  );
}

export const onboarding: Screen = {
  id: "onboarding",
  title: "Welcome",
  group: "Start",
  features: ["identity.recovery", "identity.device-keys"],
  render(root) {
    const state = h("div");
    const created = h("div");
    const phrase = h("textarea", { rows: 4, placeholder: "Enter all 24 words, separated by spaces", spellcheck: "false", autocomplete: "off" });

    root.append(
      screenHeader(
        "Welcome to Sotto",
        "No phone number, no email. Your account is a key that only your devices hold.",
        action("Unlock", () => call("unlock"), { kind: "ghost" }),
      ),
      card("This device", state),
      h(
        "div",
        { class: "grid2" },
        card(
          "Create a new identity",
          h("p", { class: "muted" }, "Generates a 24-word recovery phrase and a hardware-backed key for this device. You'll see the phrase once, then confirm it."),
          action("Create identity", () => call<NewIdentity>("create_identity"), {
            kind: "primary",
            onOk: (v) => {
              const id = v as NewIdentity;
              created.replaceChildren(
                h("p", null, "Write these down. They are the only way to restore your identity."),
                phraseView(id.recoveryPhrase),
              );
            },
          }),
          created,
        ),
        card(
          "Restore from recovery phrase",
          h("p", { class: "muted" }, "Rebuilds your identity and certifies this device. Message history comes back only from a backup or another linked device."),
          field("Recovery phrase", phrase),
          action("Restore", () => call<Profile>("restore_identity", { phrase: splitWords(phrase.value) }), { kind: "primary" }),
        ),
      ),
    );
    void load(state, () => call<IdentityState>("identity_state"), (s) => h("p", null, STATE_TEXT[s]), "Identity status unavailable.");
  },
};
