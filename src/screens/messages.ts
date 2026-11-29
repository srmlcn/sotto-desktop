import { call, type ConversationSummary, type Message } from "../core";
import { action, card, h, load, screenHeader, textInput } from "../ui";
import type { Screen } from "./types";

function convoList(items: ConversationSummary[], onPick: (c: ConversationSummary) => void): Node[] {
  return items.map((c) =>
    h("button", { class: "list-item", onclick: () => onPick(c) }, h("span", null, c.title), c.unread ? h("span", { class: "badge" }, c.unread) : null),
  );
}

function messageView(m: Message): HTMLElement {
  const text = m.body.type === "file" ? `📎 ${m.body.name}` : m.body.text;
  return h("div", { class: `msg ${m.body.type}` }, text);
}

/** Shared two-pane conversation layout for DMs and groups. */
export function conversationScreen(opts: {
  kind: "direct" | "group";
  root: HTMLElement;
  newForm: HTMLElement;
}) {
  const list = h("div", { class: "list" });
  const thread = h("div", { class: "thread" });
  const title = h("h2", null, "No conversation selected");
  const composer = textInput("Write a message");
  let current: ConversationSummary | null = null;

  const send = action("Send", () => call<Message>("send_text", { conversation: current?.id ?? "", text: composer.value }), {
    kind: "primary",
    onOk: () => (composer.value = ""),
  });
  const attach = action("Attach file", () => call("send_file", { conversation: current?.id ?? "", path: "" }));
  const callBtn = action("Call", () => call("start_call", { conversation: current?.id ?? "", video: false }));
  const videoBtn = action("Video", () => call("start_call", { conversation: current?.id ?? "", video: true }));
  const timer = action("Disappearing: off", () => call("set_disappearing_timer", { conversation: current?.id ?? "", seconds: 86400 }), {
    title: "Set a 1-day disappearing timer",
  });

  const pick = (c: ConversationSummary) => {
    current = c;
    title.textContent = c.title;
    void load(thread, () => call<Message[]>("messages", { conversation: c.id, before: null, limit: 50 }), (ms) => ms.map(messageView), "No messages yet.");
  };

  opts.root.append(
    h(
      "div",
      { class: "split" },
      h("aside", { class: "pane" }, opts.newForm, list),
      h(
        "section",
        { class: "pane main" },
        h("div", { class: "pane-head" }, title, h("div", { class: "row" }, callBtn, videoBtn, timer)),
        thread,
        h("form", { class: "composer", onsubmit: (e: Event) => { e.preventDefault(); send.click(); } }, attach, composer, send),
      ),
    ),
  );
  thread.append(h("p", { class: "empty" }, "Pick a conversation, or start a new one."));
  void load(
    list,
    () => call<ConversationSummary[]>("conversations").then((cs) => cs.filter((c) => c.kind === opts.kind)),
    (cs) => convoList(cs, pick),
    opts.kind === "direct" ? "No direct messages yet." : "No groups yet.",
  );
}

export const directMessages: Screen = {
  id: "dms",
  title: "Direct messages",
  group: "Talk",
  features: ["messaging.dm", "messaging.extras", "messaging.disappearing"],
  render(root) {
    const username = textInput("Username");
    root.append(screenHeader("Direct messages", "Every DM is a 2-member MLS group. The server only ever holds ciphertext."));
    conversationScreen({
      kind: "direct",
      root,
      newForm: card(
        "New message",
        h(
          "div",
          { class: "row" },
          username,
          action("Start", async () => {
            const contact = await call<{ account: string }>("lookup_username", { username: username.value });
            return call("start_dm", { contact: contact.account });
          }, { kind: "primary" }),
        ),
      ),
    });
  },
};
