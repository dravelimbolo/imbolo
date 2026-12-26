import { render } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter } from "react-router";

import { App } from "../app/App";
import { routes } from "../app/routes";
import { fakeApi, type Replies } from "./api";

export { fireEvent, screen, waitFor, within } from "@testing-library/react";

/** Ouvre un écran devant une fausse API. Changer `replies` change la réponse suivante. */
export function open(path: string, replies: Replies) {
  const sent = fakeApi(replies);
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(<App router={router} />);
  const go = (path: string) => router.navigate(path);
  const address = () => {
    const { pathname, search } = router.state.location;
    return new URL(pathname + search, window.location.origin);
  };
  return { address, go, replies, sent, user: userEvent.setup() };
}
