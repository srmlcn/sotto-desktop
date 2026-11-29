import { call, type Channel, type CommunitySummary, type Message } from "../core";
import { action, card, field, h, load, screenHeader, select, textInput, toggle } from "../ui";
import type { Screen } from "./types";

export const communities: Screen = {
  id: "communities",
  title: "Communities",
  group: "Talk",
  features: ["community.core"],
  render(root) {
    const list = h("div", { class: "list" });
    const name = textInput("Community name");
    const invite = textInput("Invite link");
    root.append(
      screenHeader("Communities", "Names, channels, roles and avatars are encrypted. Role changes are signed and checked by every client, so the server can't forge them."),
      h(
        "div",
        { class: "grid2" },
        card("Your communities", list),
        h(
          "div",
          { class: "stack" },
          card("Create a community", field("Name", name), action("Create", () => call("create_community", { name: name.value || "New community" }), { kind: "primary" })),
          card("Join with an invite", field("Invite", invite), action("Join", () => call("join_community", { invite: invite.value }), { kind: "primary" })),
        ),
      ),
    );
    void load(
      list,
      () => call<CommunitySummary[]>("communities"),
      (cs) => cs.map((c) => h("div", { class: "list-item" }, c.name, h("span", { class: "muted" }, `${c.memberCount} members`))),
      "You're not in any communities yet.",
    );
  },
};

export const channels: Screen = {
  id: "channels",
  title: "Channels",
  group: "Talk",
  features: ["community.core"],
  async render(root) {
    const picker = select([["", "No community selected"]]);
    const list = h("div", { class: "list" });
    const thread = h("div", { class: "thread" });
    const composer = textInput("Message #channel");
    const chName = textInput("channel-name");
    const chKind = select([["text", "Text"], ["voice", "Voice"]]);
    const [privToggle, priv] = toggle("Private (separate MLS group)", false);
    let current: Channel | null = null;
    const send = action("Send", () => call("send_channel_text", { channel: current?.id ?? "", text: composer.value }), {
      kind: "primary",
      onOk: () => (composer.value = ""),
    });

    const showChannels = () =>
      load(
        list,
        () => call<Channel[]>("channels", { community: picker.value }),
        (cs) =>
          cs.map((c) =>
            h("button", {
              class: "list-item",
              onclick: () => {
                current = c;
                void load(thread, () => call<Message[]>("channel_messages", { channel: c.id, before: null, limit: 50 }), (ms) => ms.map((m) => h("div", { class: "msg" }, m.body.type === "file" ? m.body.name : m.body.text)), "No messages yet.");
              },
            }, `${c.kind === "voice" ? "🔊" : "#"} ${c.name}${c.private ? " 🔒" : ""}`),
          ),
        "No channels.",
      );

    root.append(
      screenHeader("Channels", "Public channels share the community's MLS group; private channels are their own groups. History is stored as ciphertext and scrolls back.", picker),
      h(
        "div",
        { class: "split" },
        h(
          "aside",
          { class: "pane" },
          list,
          card(
            "New channel",
            field("Name", chName),
            field("Type", chKind),
            privToggle,
            action("Create channel", () => call("create_channel", { community: picker.value, name: chName.value, kind: chKind.value, private: priv.checked }), { kind: "primary" }),
          ),
        ),
        h(
          "section",
          { class: "pane main" },
          thread,
          h(
            "form",
            { class: "composer", onsubmit: (e: Event) => { e.preventDefault(); send.click(); } },
            composer,
            send,
          ),
        ),
      ),
    );
    thread.append(h("p", { class: "empty" }, "Pick a channel."));
    picker.addEventListener("change", () => void showChannels());
    try {
      const cs = await call<CommunitySummary[]>("communities");
      for (const c of cs) picker.append(h("option", { value: c.id }, c.name));
    } catch {
      // The communities screen shows the gap; here the picker just stays empty.
    }
    await showChannels();
  },
};
