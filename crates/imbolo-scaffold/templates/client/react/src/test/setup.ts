import "./language";

import { cleanup, configure } from "@testing-library/react";
import { afterEach, vi } from "vitest";

// Le premier écran se charge lentement sur une machine occupée.
configure({ asyncUtilTimeout: 4000 });

// jsdom ne fait pas défiler la page.
window.scrollTo = vi.fn();

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});
