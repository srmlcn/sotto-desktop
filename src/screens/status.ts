import { call, type FeatureInfo, type FeatureStatus, type TrustCheck } from "../core";
import { appInfo, card, h, load, screenHeader } from "../ui";
import type { Screen } from "./types";

const ORDER: FeatureStatus[] = ["verified", "working", "stub", "notStarted"];
const LABEL: Record<FeatureStatus, string> = {
  notStarted: "Not started",
  stub: "Stub",
  working: "Working",
  verified: "Verified",
};
const PHASE: Record<FeatureInfo["phase"], string> = { mvp: "MVP", v1: "v1", later: "Later" };

const MILESTONES: Record<number, string> = {
  1: "Desktop shell + stubbed core",
  2: "Identity",
  3: "Local DMs",
  4: "Key transparency + trust checks",
  5: "Groups, sealed sender, offline queue",
  6: "Files",
  7: "Calls + SFU",
  8: "Communities",
  9: "Streaming",
  10: "Reproducible builds, mobile, audit",
};

export function pill(status: FeatureStatus): HTMLElement {
  return h("span", { class: `pill ${status}` }, LABEL[status]);
}

function summary(features: FeatureInfo[]): HTMLElement {
  const counts = Object.fromEntries(ORDER.map((s) => [s, features.filter((f) => f.status === s).length])) as Record<FeatureStatus, number>;
  const total = features.length;
  const bar = h("div", { class: "bar", role: "img", "aria-label": "Feature status breakdown" });
  for (const s of ORDER) {
    if (counts[s]) bar.append(h("span", { class: `seg ${s}`, style: `flex:${counts[s]}`, title: `${LABEL[s]}: ${counts[s]}` }));
  }
  return h(
    "div",
    { class: "summary" },
    h(
      "div",
      { class: "stats" },
      ...ORDER.map((s) => h("div", { class: "stat" }, h("span", { class: "num" }, counts[s]), pill(s))),
      h("div", { class: "stat" }, h("span", { class: "num" }, total), h("span", { class: "muted" }, "Total")),
    ),
    bar,
  );
}

function table(features: FeatureInfo[]): HTMLElement {
  const groups = new Map<number | null, FeatureInfo[]>();
  for (const f of features) {
    const list = groups.get(f.milestone) ?? [];
    list.push(f);
    groups.set(f.milestone, list);
  }
  const keys = [...groups.keys()].sort((a, b) => (a ?? 99) - (b ?? 99));
  const body = h("tbody");
  for (const k of keys) {
    const label = k === null ? "Not yet on the roadmap" : `Milestone ${k}: ${MILESTONES[k] ?? ""}`;
    body.append(h("tr", { class: "group" }, h("th", { colspan: 4, scope: "colgroup" }, label)));
    for (const f of groups.get(k)!) {
      body.append(
        h(
          "tr",
          null,
          h("td", null, h("div", { class: "fname" }, f.name), h("code", { class: "fid" }, f.id)),
          h("td", { class: "muted" }, f.description),
          h("td", null, PHASE[f.phase]),
          h("td", null, pill(f.status)),
        ),
      );
    }
  }
  return h(
    "table",
    { class: "features" },
    h("thead", null, h("tr", null, h("th", null, "Feature"), h("th", null, "What it does"), h("th", null, "Phase"), h("th", null, "Status"))),
    body,
  );
}

export const status: Screen = {
  id: "status",
  title: "Project status",
  group: "Project",
  features: ["app.project-status"],
  async render(root) {
    const sum = h("div");
    const list = h("div");
    const checks = h("div");
    const version = h("span", { class: "muted" });
    root.append(
      screenHeader("Project status", "Read live from sotto-core. Nothing on this screen is hard-coded.", version),
      card(null, sum),
      card("Trust checks", h("p", { class: "muted" }, "Automated tests that prove each trust claim, such as a swapped key triggering a warning."), checks),
      card("Features", list),
    );
    appInfo().then((i) => (version.textContent = `app ${i.appVersion} · core ${i.coreVersion}`)).catch(() => {});
    await load(list, () => call<FeatureInfo[]>("features"), (fs) => {
      sum.replaceChildren(summary(fs));
      return table(fs);
    }, "No features reported.");
    await load(
      checks,
      () => call<TrustCheck[]>("trust_checks"),
      (cs) => cs.map((c) => h("div", { class: "check" }, h("strong", null, c.name), h("span", { class: "muted" }, c.claim), h("span", { class: `pill ${c.result}` }, c.result))),
      "No trust checks run yet.",
    );
  },
};
