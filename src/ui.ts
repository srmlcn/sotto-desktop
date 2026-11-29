// Small DOM helpers and the shared ways a screen shows sotto-core results and gaps.

import { call, isCoreError, isNotImplemented, type NotImplemented } from "./core";

type Child = Node | string | number | null | undefined | false;
type Attrs = Record<string, string | boolean | number | EventListener | null | undefined>;

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs?: Attrs | null,
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs ?? {})) {
    if (v === null || v === undefined || v === false) continue;
    if (k.startsWith("on") && typeof v === "function") {
      el.addEventListener(k.slice(2), v);
    } else if (k === "class") {
      el.className = String(v);
    } else if (v === true) {
      el.setAttribute(k, "");
    } else {
      el.setAttribute(k, String(v));
    }
  }
  for (const c of children) {
    if (c === null || c === undefined || c === false) continue;
    el.append(c instanceof Node ? c : document.createTextNode(String(c)));
  }
  return el;
}

export function milestoneText(m: number | null): string {
  return m === null ? "not yet scheduled" : `milestone ${m}`;
}

let navigate: (screen: string) => void = () => {};
export function setNavigator(fn: (screen: string) => void) {
  navigate = fn;
}

// ---- Alerts --------------------------------------------------------------------

/** Shows any error from the core as an in-app alert. NotImplemented gets its own copy. */
export function showError(err: unknown) {
  const dialog = document.getElementById("alert") as HTMLDialogElement;
  const close = () => dialog.close();
  let body: Node[];
  if (isNotImplemented(err)) {
    body = [
      h("p", { class: "eyebrow" }, "Not built yet"),
      h("h2", { id: "alert-title" }, err.featureName),
      h(
        "p",
        null,
        `This arrives in ${milestoneText(err.milestone)}. The app called `,
        h("code", null, err.operation),
        " and sotto-core answered NotImplemented.",
      ),
      h(
        "div",
        { class: "row end" },
        h(
          "button",
          { class: "ghost", onclick: () => { close(); navigate("status"); } },
          "Open Project status",
        ),
        h("button", { class: "primary", onclick: close, autofocus: true }, "OK"),
      ),
    ];
  } else {
    const message = isCoreError(err) && err.kind === "invalidInput"
      ? err.message
      : err instanceof Error ? err.message : String(err);
    body = [
      h("p", { class: "eyebrow danger" }, isCoreError(err) ? "Check your input" : "Error"),
      h("h2", { id: "alert-title" }, "That didn't work"),
      h("p", null, message),
      h("div", { class: "row end" }, h("button", { class: "primary", onclick: close, autofocus: true }, "OK")),
    ];
  }
  dialog.replaceChildren(...body);
  dialog.showModal();
}

/** A button that runs a core call and shows its error as an alert. */
export function action(
  label: string,
  run: () => Promise<unknown>,
  opts: { kind?: "primary" | "ghost" | "danger"; onOk?: (v: unknown) => void; title?: string } = {},
): HTMLButtonElement {
  // type="button" so these never act as a form's implicit submit button.
  const btn = h("button", { type: "button", class: opts.kind ?? "ghost", title: opts.title ?? null }, label);
  btn.addEventListener("click", async () => {
    btn.disabled = true;
    try {
      const v = await run();
      opts.onOk?.(v);
    } catch (e) {
      showError(e);
    } finally {
      btn.disabled = false;
    }
  });
  return btn;
}

/** Inline banner for a section whose data comes from an unbuilt feature. */
export function gapNotice(err: NotImplemented): HTMLElement {
  return h(
    "div",
    { class: "gap", role: "status" },
    h("span", { class: "pill stub" }, "Stub"),
    h(
      "span",
      null,
      h("strong", null, err.featureName),
      ` isn't built yet (${milestoneText(err.milestone)}). `,
      h("code", null, err.operation),
      " returned NotImplemented.",
    ),
  );
}

/**
 * Loads data from the core into `container`. On NotImplemented it shows a gap notice
 * plus the empty state, so the screen still renders.
 */
export async function load<T>(
  container: HTMLElement,
  fetch: () => Promise<T>,
  render: (data: T) => Node | Node[],
  empty: string,
  opts: { rethrow?: boolean } = {},
): Promise<T | null> {
  container.replaceChildren(h("p", { class: "muted" }, "Loading…"));
  try {
    const data = await fetch();
    const out = render(data);
    const nodes = Array.isArray(out) ? out : [out];
    container.replaceChildren(...(nodes.length ? nodes : [h("p", { class: "empty" }, empty)]));
    return data;
  } catch (e) {
    const parts: Node[] = [];
    if (isNotImplemented(e)) parts.push(gapNotice(e));
    else parts.push(h("div", { class: "gap error" }, e instanceof Error ? e.message : JSON.stringify(e)));
    parts.push(h("p", { class: "empty" }, empty));
    container.replaceChildren(...parts);
    // A load the user triggered (e.g. Refresh) also raises the error so its button alerts.
    if (opts.rethrow) throw e;
    return null;
  }
}

// ---- Layout pieces ------------------------------------------------------------------

export function screenHeader(title: string, subtitle: string, ...actions: Node[]): HTMLElement {
  return h(
    "header",
    { class: "screen-header" },
    h("div", null, h("h1", null, title), h("p", { class: "muted" }, subtitle)),
    h("div", { class: "row" }, ...actions),
  );
}

export function card(title: string | null, ...children: Child[]): HTMLElement {
  return h("section", { class: "card" }, title ? h("h2", null, title) : null, ...children);
}

export function field(label: string, input: HTMLElement, hint?: string): HTMLElement {
  return h("label", { class: "field" }, h("span", null, label), input, hint ? h("small", { class: "muted" }, hint) : null);
}

export function textInput(placeholder: string, value = ""): HTMLInputElement {
  const el = h("input", { type: "text", placeholder, spellcheck: "false" });
  el.value = value;
  return el;
}

export function select(options: [string, string][], value?: string): HTMLSelectElement {
  const el = h("select", null, ...options.map(([v, label]) => h("option", { value: v }, label)));
  if (value !== undefined) el.value = value;
  return el;
}

export function toggle(label: string, checked: boolean): [HTMLElement, HTMLInputElement] {
  const input = h("input", { type: "checkbox" });
  input.checked = checked;
  return [h("label", { class: "toggle" }, input, h("span", null, label)), input];
}

export function splitWords(s: string): string[] {
  return s.trim().split(/\s+/).filter(Boolean);
}

export async function appInfo() {
  return call<{ appVersion: string; coreVersion: string }>("app_info");
}
