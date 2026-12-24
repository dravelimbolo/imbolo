import "./language";

import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";

// jsdom ne fait pas défiler la page.
window.scrollTo = vi.fn();

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});
