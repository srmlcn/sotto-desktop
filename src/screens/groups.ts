import { call } from "../core";
import { action, card, field, screenHeader, splitWords, textInput } from "../ui";
import { conversationScreen } from "./messages";
import type { Screen } from "./types";

export const groups: Screen = {
  id: "groups",
  title: "Groups",
  group: "Talk",
  features: ["messaging.groups"],
  render(root) {
    const name = textInput("Group name");
    const members = textInput("Account IDs, space separated");
    root.append(
      screenHeader(
        "Groups",
        "Up to 100 members. Every add, removal and new device shows up as a message; no server path can add anyone silently.",
      ),
    );
    conversationScreen({
      kind: "group",
      root,
      newForm: card(
        "New group",
        field("Name", name),
        field("Members", members),
        action("Create group", () => call("create_group", { name: name.value || "New group", members: splitWords(members.value) }), { kind: "primary" }),
      ),
    });
  },
};
