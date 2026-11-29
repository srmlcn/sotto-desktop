import { call, inTauri, type FeatureInfo, type FeatureStatus, type IdentityState } from "./core";
import { SCREENS, type Screen } from "./screens";
import { h, setNavigator, showError } from "./ui";

const RANK: Record<FeatureStatus, number> = { notStarted: 0, stub: 1, working: 2, verified: 3 };
const GROUPS: Screen["group"][] = ["Start", "Talk", "Share", "Account", "Project"];

let featureStatus = new Map<string, FeatureStatus>();

/** A screen is only as far along as its least-finished feature. */
function screenStatus(s: Screen): FeatureStatus | null {
  const known = s.features.map((f) => featureStatus.get(f)).filter((x): x is FeatureStatus => !!x);
  if (!known.length) return null;
  return known.reduce((a, b) => (RANK[a] <= RANK[b] ? a : b));
}

function sidebar(active: string): HTMLElement {
  const nav = h("nav", { class: "sidebar", "aria-label": "Screens" }, h("div", { class: "brand" }, h("img", { src: "/icon.svg", alt: "" }), "Sotto"));
  for (const g of GROUPS) {
    const items = SCREENS.filter((s) => s.group === g);
    nav.append(h("p", { class: "nav-group" }, g));
    for (const s of items) {
      const st = screenStatus(s);
      nav.append(
        h(
          "a",
          { href: `#${s.id}`, class: s.id === active ? "nav-item active" : "nav-item", "aria-current": s.id === active ? "page" : null },
          h("span", null, s.title),
          st ? h("span", { class: `dot ${st}`, title: st }) : null,
        ),
      );
    }
  }
  return nav;
}

async function show(id: string) {
  const screen = SCREENS.find((s) => s.id === id) ?? SCREENS[0];
  const app = document.getElementById("app")!;
  const main = h("main", { class: "screen" });
  const banner = inTauri
    ? h("div", { class: "banner" }, "Milestone 1 preview: most features are stubs and say so when you use them. ", h("a", { href: "#status" }, "See Project status"))
    : h("div", { class: "banner error" }, "Open this inside the Sotto desktop app (npm run tauri dev). In a plain browser there's no sotto-core to call.");
  app.replaceChildren(sidebar(screen.id), h("div", { class: "content" }, banner, main));
  try {
    await screen.render(main);
  } catch (e) {
    showError(e);
  }
}

async function boot() {
  setNavigator((id) => (location.hash = id));
  try {
    const fs = await call<FeatureInfo[]>("features");
    featureStatus = new Map(fs.map((f) => [f.id, f.status]));
  } catch {
    // Sidebar renders without status dots.
  }
  window.addEventListener("hashchange", () => void show(location.hash.slice(1)));
  if (location.hash) return show(location.hash.slice(1));
  // A device with an identity opens on conversations; everything else starts at Welcome.
  let start = "onboarding";
  try {
    const st = await call<IdentityState>("identity_state");
    if (st !== "none") start = "dms";
  } catch {
    // Identity isn't built yet, so there's never an identity: stay on Welcome.
  }
  location.hash = start;
}

void boot();
