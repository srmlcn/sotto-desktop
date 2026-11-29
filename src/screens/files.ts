import { call, type Transfer } from "../core";
import { action, card, field, h, load, screenHeader, textInput } from "../ui";
import type { Screen } from "./types";

function size(n: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (n >= 1024 && i < units.length - 1) { n /= 1024; i++; }
  return `${n.toFixed(i ? 1 : 0)} ${units[i]}`;
}

export const files: Screen = {
  id: "files",
  title: "Files",
  group: "Share",
  features: ["files.transfer"],
  render(root) {
    const list = h("div", { class: "list" });
    const path = textInput("/path/to/file");
    const conversation = textInput("Conversation ID");
    root.append(
      screenHeader("Files", "Encrypted on your device, chunked and verified with BLAKE3. The server stores ciphertext and sees only sizes."),
      h(
        "div",
        { class: "grid2" },
        card("Transfers", list),
        card(
          "Send a file",
          field("File", path, "A native file picker arrives with the files milestone."),
          field("To", conversation),
          action("Encrypt and send", () => call("send_file", { conversation: conversation.value, path: path.value }), { kind: "primary" }),
        ),
      ),
    );
    void load(
      list,
      () => call<Transfer[]>("transfers"),
      (ts) =>
        ts.map((t) =>
          h(
            "div",
            { class: "list-item" },
            h("span", null, `${t.direction === "upload" ? "↑" : "↓"} ${t.name}`),
            h("span", { class: "muted" }, `${size(t.transferred)} / ${size(t.size)}`),
            t.state === "paused"
              ? action("Resume", () => call("resume_transfer", { transfer: t.id }))
              : action("Pause", () => call("pause_transfer", { transfer: t.id })),
          ),
        ),
      "No transfers.",
    );
  },
};
