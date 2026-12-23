import { render } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createMemoryRouter } from "react-router";
import { vi } from "vitest";

import { App } from "../app/App";
import { routes } from "../app/routes";

type Reply = [status: number, body?: unknown, headers?: Record<string, string>];

/** Requête reçue par la fausse API. */
export interface Sent {
  route: string;
  body: unknown;
}

/**
 * Ouvre un écran devant une fausse API.
 * Les réponses sont classées par méthode et chemin, comme « GET /auth/moi ».
 */
export function open(path: string, replies: Record<string, Reply>) {
  const sent: Sent[] = [];
  vi.stubGlobal(
    "fetch",
    async (input: Request | string, init?: RequestInit) => {
      const url = new URL(
        typeof input === "string" ? input : input.url,
        window.location.origin,
      );
      const request = new Request(
        typeof input === "string" ? url : input,
        init,
      );
      const route = `${request.method} ${url.pathname}`;
      const text = await request.text();
      sent.push({
        route,
        body: text ? (JSON.parse(text) as unknown) : undefined,
      });
      const [status, body, headers] = replies[route] ?? [
        404,
        { kind: "not_found", message: `sans réponse : ${route}` },
      ];
      if (body === undefined) return new Response(null, { status, headers });
      return Response.json(body, { status, headers });
    },
  );
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(<App router={router} />);
  return { router, sent, replies, user: userEvent.setup() };
}
