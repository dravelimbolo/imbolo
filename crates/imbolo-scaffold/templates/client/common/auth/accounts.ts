import { call } from "./call";
import { client } from "./generated/client.gen";
import type { Session } from "./session";

// Certaines adresses n'existent qu'après fw add mail : elles sont donc écrites ici, sans
// dépendre des fonctions produites depuis openapi.json.
const get = <T>(url: string) => call<T>(client.get<{ 200: T }>({ url }));
const post = <T = unknown>(url: string, body: Record<string, unknown>) =>
  call<T>(client.post<{ 200: T }>({ url, body }));

export interface SignIn {
  email: string;
  password: string;
  /** Obligatoire si la double authentification est active. */
  code: string | null;
}

export const signIn = (body: SignIn) =>
  post<Session>("/auth/connexion", { ...body });

/** Avec l'envoi de messages, seule l'adresse est demandée : la suite passe par le lien reçu. */
export const register = (body: { email: string; password?: string }) =>
  post("/auth/inscription", body);

/** Dit si chacun peut créer son compte. Sinon, seul un administrateur en crée. */
export const registration = {
  queryKey: ["auth", "inscription"],
  queryFn: () => get<{ open: boolean }>("/auth/inscription"),
};

export const askForLink = (email: string) =>
  post("/auth/mot-de-passe/oubli", { email });

/** Le jeton vient du lien reçu. Il crée le compte ou remplace le mot de passe. */
export const choosePassword = (token: string, password: string) =>
  post("/auth/mot-de-passe/choix", { token, password });

/** Page demandée avant la connexion. Une adresse extérieure est refusée. */
export function nextPage(search: URLSearchParams): string {
  const next = search.get("suite") ?? "/";
  // Un navigateur retire les tabulations et les retours à la ligne : « /⇥/site » en sortirait.
  return /^\/(?![/\\])[^\s\\]*$/.test(next) ? next : "/";
}
