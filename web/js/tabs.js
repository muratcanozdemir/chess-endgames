// Tab order and keyboard movement (no DOM), so they can be tested without a browser.

export const TABS = ["game", "catalog", "history", "rules"];

/**
 * The tab a key moves to, following the WAI-ARIA tabs pattern: arrows move one step and wrap, Home
 * and End jump to the ends. `visible` lists the tabs that are shown (the history tab is hidden
 * until a library is loaded). Returns `null` for any other key or if `current` is not visible.
 */
export function nextTab(visible, current, key) {
  const i = visible.indexOf(current);
  if (i < 0) return null;
  switch (key) {
    case "ArrowRight":
      return visible[(i + 1) % visible.length];
    case "ArrowLeft":
      return visible[(i - 1 + visible.length) % visible.length];
    case "Home":
      return visible[0];
    case "End":
      return visible[visible.length - 1];
    default:
      return null;
  }
}

/** The tab named by a URL hash (`#catalog`), or `"game"` for anything else. */
export const tabFromHash = (hash) => (TABS.includes(String(hash).replace(/^#/, "")) ? String(hash).replace(/^#/, "") : "game");
