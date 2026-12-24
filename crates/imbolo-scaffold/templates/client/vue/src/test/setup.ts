import "./language";

import { afterEach, vi } from "vitest";

import { close } from "./app";

// jsdom ne fait pas défiler la page.
window.scrollTo = vi.fn();

afterEach(() => {
  close();
  vi.unstubAllGlobals();
});
