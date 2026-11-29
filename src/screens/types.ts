export interface Screen {
  id: string;
  title: string;
  /** Sidebar group. */
  group: "Start" | "Talk" | "Share" | "Account" | "Project";
  /** sotto-core feature ids this screen exercises, for the status badge in the sidebar. */
  features: string[];
  render(root: HTMLElement): void | Promise<void>;
}
