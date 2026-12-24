import { useQuery } from "@tanstack/react-query";

import { readSession } from "../api/session";

export const SESSION = ["session"];

/** Personne connectée : null si personne ne l'est, undefined pendant la lecture. */
export function useSession() {
  return useQuery({ queryKey: SESSION, queryFn: readSession });
}
