import "./language";

import { configure } from "@testing-library/dom";
import { afterEach, vi } from "vitest";

import { close } from "./app";

// Le premier écran se charge lentement sur une machine occupée.
configure({ asyncUtilTimeout: 4000 });

// jsdom ne fait pas défiler la page.
window.scrollTo = vi.fn();

afterEach(() => {
  close();
  vi.unstubAllGlobals();
});
