import { call, type CallInfo } from "../core";
import { action, card, h, screenHeader, textInput } from "../ui";
import type { Screen } from "./types";

export const voice: Screen = {
  id: "voice",
  title: "Voice and video",
  group: "Talk",
  features: ["media.calls", "media.voice-channels"],
  render(root) {
    let active: CallInfo | null = null;
    let muted = false;
    const status = h("p", { class: "muted" }, "Not in a call.");
    const channel = textInput("Voice channel ID");
    const conversation = textInput("Conversation ID");
    const onJoin = (v: unknown) => {
      active = v as CallInfo;
      status.textContent = `In a call with ${active.participants.length} people${active.relayed ? " (relayed)" : ""}.`;
    };
    const muteBtn = action("Mute", () => call("set_muted", { call: active?.id ?? "", muted: !muted }), {
      onOk: () => { muted = !muted; muteBtn.textContent = muted ? "Unmute" : "Mute"; },
    });

    root.append(
      screenHeader("Voice and video", "1:1 calls go direct when possible. Voice channels go through an SFU that forwards encrypted frames it can't decode."),
      h(
        "div",
        { class: "grid2" },
        card("Call someone", h("div", { class: "row" }, conversation, action("Voice call", () => call("start_call", { conversation: conversation.value, video: false }), { kind: "primary", onOk: onJoin }), action("Video call", () => call("start_call", { conversation: conversation.value, video: true }), { onOk: onJoin }))),
        card("Join a voice channel", h("div", { class: "row" }, channel, action("Join", () => call("join_voice_channel", { channel: channel.value }), { kind: "primary", onOk: onJoin }))),
      ),
      card(
        "Current call",
        status,
        h("div", { class: "row" }, muteBtn, action("Leave", () => call("leave_call", { call: active?.id ?? "" }), { kind: "danger", onOk: () => { active = null; status.textContent = "Not in a call."; } })),
      ),
    );
  },
};
