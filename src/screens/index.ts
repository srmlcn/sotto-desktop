import { channels, communities } from "./communities";
import { contacts } from "./contacts";
import { devices } from "./devices";
import { files } from "./files";
import { groups } from "./groups";
import { directMessages } from "./messages";
import { onboarding } from "./onboarding";
import { settings } from "./settings";
import { status } from "./status";
import { streaming } from "./streaming";
import type { Screen } from "./types";
import { voice } from "./voice";

export type { Screen };

/** Sidebar order. */
export const SCREENS: Screen[] = [
  onboarding,
  directMessages,
  groups,
  communities,
  channels,
  voice,
  files,
  streaming,
  contacts,
  devices,
  settings,
  status,
];
