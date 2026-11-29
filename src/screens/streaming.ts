import { call, type StreamInfo } from "../core";
import { action, card, field, h, load, screenHeader, select, textInput } from "../ui";
import type { Screen } from "./types";

const LAYERS: [string, string][] = [
  ["720p30", "720p 30 fps"],
  ["1080p60", "1080p 60 fps"],
  ["Source", "Source (up to 4K 60 fps)"],
];

export const streaming: Screen = {
  id: "streaming",
  title: "Go live",
  group: "Share",
  features: ["media.streaming"],
  render(root) {
    let live: StreamInfo | null = null;
    const source = select([["screen", "Entire screen"], ["window", "One window"], ["camera", "Camera"]]);
    const maxLayer = select(LAYERS, "Source");
    const channel = textInput("Voice channel ID");
    const community = textInput("Community ID");
    const streams = h("div", { class: "list" });
    const watchLayer = select([["", "Auto (fits your bandwidth)"], ...LAYERS]);

    const showStreams = (rethrow = false) =>
      load(
        streams,
        () => call<StreamInfo[]>("live_streams", { community: community.value }),
        (ss) =>
          ss.map((s) =>
            h(
              "div",
              { class: "list-item" },
              h("span", null, `${s.streamer} in ${s.channel}`),
              action("Watch", () => call("watch_stream", { stream: s.id, layer: watchLayer.value || null }), { kind: "primary" }),
            ),
          ),
        "Nobody is live.",
        { rethrow },
      );

    root.append(
      screenHeader("Go live", "You upload each quality layer once; the server copies encrypted packets to every viewer, and each viewer picks a layer."),
      h(
        "div",
        { class: "grid2" },
        card(
          "Stream",
          field("Source", source),
          field("Highest quality", maxLayer, "Upload ≈ the sum of the layers you send (about 10–45 Mbps for 720p + 1080p + 4K)."),
          field("Channel", channel),
          h(
            "div",
            { class: "row" },
            action("Go live", () => call<StreamInfo>("start_stream", { channel: channel.value, source: source.value, maxLayer: maxLayer.value }), { kind: "primary", onOk: (v) => (live = v as StreamInfo) }),
            action("Stop", () => call("stop_stream", { stream: live?.id ?? "" }), { kind: "danger" }),
          ),
        ),
        card(
          "Watch",
          h("div", { class: "row" }, community, action("Refresh", () => showStreams(true))),
          field("Quality", watchLayer),
          streams,
        ),
      ),
    );
    void showStreams();
  },
};
