import { call, type Contact } from "../core";
import { action, card, h, load, screenHeader, textInput } from "../ui";
import type { Screen } from "./types";

export const contacts: Screen = {
  id: "contacts",
  title: "Contacts",
  group: "Account",
  features: ["trust.key-transparency"],
  render(root) {
    const list = h("div", { class: "list" });
    const username = textInput("Username");
    const result = h("div");
    root.append(
      screenHeader("Contacts", "Every key comes with a proof from the public transparency log, so we can't hand you a fake key for someone."),
      h(
        "div",
        { class: "grid2" },
        card("Contacts", list),
        card(
          "Find someone",
          h("div", { class: "row" }, username, action("Look up", () => call<Contact>("lookup_username", { username: username.value }), {
            kind: "primary",
            onOk: (v) => result.replaceChildren(h("p", null, `Found ${(v as Contact).account}`)),
          })),
          result,
        ),
      ),
    );
    void load(
      list,
      () => call<Contact[]>("contacts"),
      (cs) =>
        cs.map((c) =>
          h(
            "div",
            { class: "list-item" },
            h("span", null, c.username ?? c.account),
            h("span", { class: `pill ${c.ktOk ? "verified" : "fail"}` }, c.ktOk ? "Log proof OK" : "Log proof failed"),
            c.verified
              ? h("span", { class: "muted" }, "Verified in person")
              : action("Verify", () => call("mark_verified", { contact: c.account })),
          ),
        ),
      "No contacts yet.",
    );
  },
};
