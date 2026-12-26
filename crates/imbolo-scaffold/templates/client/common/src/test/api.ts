import { vi } from "vitest";

export type Reply = [
  status: number,
  body?: unknown,
  headers?: Record<string, string>,
];
/** Réponses classées par méthode et chemin sans `/api/v1`, comme « GET /auth/moi ». */
export type Replies = Record<string, Reply>;

/** Requête reçue par la fausse API. */
export interface Sent {
  route: string;
  /** Paramètres écrits après `?`. */
  query: Record<string, string>;
  /** JSON lu, ou `{ type, content }` pour un fichier. */
  body: unknown;
}

/** Remplace l'API. Rend la liste des requêtes, remplie au fur et à mesure. */
export function fakeApi(replies: Replies): Sent[] {
  const sent: Sent[] = [];
  const answer = async (input: Request | string, init?: RequestInit) => {
    const isText = typeof input === "string";
    const url = new URL(isText ? input : input.url, window.location.origin);
    const request = new Request(isText ? url : input, init);
    // Sans la version de l'API, l'adresse reste entière et ne trouve aucune réponse.
    const path = url.pathname.replace(/^\/api\/v1\//, "/");
    const isVersioned = path !== url.pathname;
    const route = `${request.method} ${isVersioned ? path : `hors API ${path}`}`;
    const text = await request.text();
    const type = request.headers.get("content-type");
    const isFile = type === "application/octet-stream";
    const json = () => (text ? (JSON.parse(text) as unknown) : undefined);
    const body = isFile ? { type, content: text } : json();
    const query = Object.fromEntries(url.searchParams);
    sent.push({ route, query, body });
    const [status, content, headers] = replies[route] ?? [
      404,
      { kind: "not_found", message: `sans réponse : ${route}` },
    ];
    if (content === undefined) return new Response(null, { status, headers });
    return Response.json(content, { status, headers });
  };
  vi.stubGlobal("fetch", answer);
  return sent;
}
