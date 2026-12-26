import userEvent from "@testing-library/user-event";
import type { App } from "vue";
import { createMemoryHistory } from "vue-router";

import { create } from "../app/create";
import { fakeApi, type Replies } from "./api";

export { fireEvent, screen, waitFor, within } from "@testing-library/dom";

let opened: App | undefined;

/** Ouvre un écran devant une fausse API. Changer `replies` change la réponse suivante. */
export function open(path: string, replies: Replies) {
  const sent = fakeApi(replies);
  const { app, router } = create(createMemoryHistory());
  const host = document.createElement("div");
  document.body.append(host);
  void router.push(path);
  app.mount(host);
  opened = app;
  const go = (path: string) => router.push(path);
  const address = () =>
    new URL(router.currentRoute.value.fullPath, window.location.origin);
  return { address, go, replies, sent, user: userEvent.setup() };
}

/** Appelé après chaque test. */
export function close(): void {
  opened?.unmount();
  opened = undefined;
  document.body.replaceChildren();
}
