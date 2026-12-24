import { injectQuery } from "@tanstack/angular-query";

import { readSession } from "../api/session";

export const SESSION = ["session"];

/** Personne connectée : null si personne ne l'est, undefined pendant la lecture. */
export function injectSession() {
  return injectQuery(() => ({ queryKey: SESSION, queryFn: readSession }));
}
