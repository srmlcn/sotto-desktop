// Typed wrappers over the Tauri commands, which forward one-to-one to sotto-core.
// Argument names are camelCase here; Tauri maps them to the Rust snake_case names.

import { invoke } from "@tauri-apps/api/core";

export type FeatureStatus = "notStarted" | "stub" | "working" | "verified";
export type Phase = "mvp" | "v1" | "later";

export interface FeatureInfo {
  id: string;
  name: string;
  description: string;
  phase: Phase;
  milestone: number | null;
  status: FeatureStatus;
}

export type CoreError =
  | {
      kind: "notImplemented";
      feature: string;
      featureName: string;
      operation: string;
      milestone: number | null;
    }
  | { kind: "invalidInput"; message: string };

export type NotImplemented = Extract<CoreError, { kind: "notImplemented" }>;

export function isCoreError(e: unknown): e is CoreError {
  return typeof e === "object" && e !== null && "kind" in e;
}

export function isNotImplemented(e: unknown): e is NotImplemented {
  return isCoreError(e) && e.kind === "notImplemented";
}

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!inTauri) {
    return Promise.reject(new Error("Not running inside the Sotto desktop app (no Tauri bridge)."));
  }
  return invoke<T>(cmd, args);
}

// ---- Types mirrored from sotto_core::types ---------------------------------------

export type IdentityState = "none" | "locked" | "unlocked";
export interface NewIdentity { account: string; recoveryPhrase: string[] }
export interface Profile { account: string; username: string | null; safetyNumber: string }
export type KeystoreKind = "secureEnclave" | "tpm" | "strongBox" | "passphrase";
export interface Device { id: string; name: string; keystore: KeystoreKind; thisDevice: boolean; addedAtMs: number }
export interface LinkCode { code: string; expiresAtMs: number }
export interface Contact { account: string; username: string | null; verified: boolean; ktOk: boolean }
export interface TrustCheck { name: string; claim: string; result: "pass" | "fail" | "notRun"; detail: string | null }
export interface ConversationSummary {
  id: string; kind: "direct" | "group"; title: string; memberCount: number; unread: number; lastActivityMs: number | null;
}
export type MessageBody =
  | { type: "text"; text: string }
  | { type: "file"; transfer: string; name: string; size: number }
  | { type: "system"; text: string };
export interface Message { id: string; conversation: string; sender: string | null; sentAtMs: number; body: MessageBody }
export interface Member { account: string; username: string | null; devices: number }
export interface CommunitySummary { id: string; name: string; memberCount: number }
export interface Channel { id: string; community: string; name: string; kind: "text" | "voice"; private: boolean }
export interface Transfer {
  id: string; name: string; size: number; transferred: number;
  direction: "upload" | "download"; state: "queued" | "active" | "paused" | "done" | "failed";
}
export interface CallInfo { id: string; participants: string[]; relayed: boolean }
export type StreamSource = "screen" | "window" | "camera";
export interface QualityLayer { label: string; width: number; height: number; fps: number; kbps: number }
export interface StreamInfo { id: string; channel: string; streamer: string; layers: QualityLayer[] }
export interface Settings { serverUrl: string; linkPreviews: boolean; alwaysRelayCalls: boolean }
export interface AppInfo { appVersion: string; coreVersion: string }
