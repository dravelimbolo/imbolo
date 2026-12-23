import {
  MutationCache,
  QueryCache,
  QueryClient,
} from "@tanstack/angular-query";

import { ApiError, isRefusal } from "../api/call";
import { SESSION } from "./session";

/** Cache des données lues dans l'API. */
export function createQueries(): QueryClient {
  // Une session terminée ailleurs renvoie à la connexion dès le premier refus.
  const onError = (error: Error) => {
    if (error instanceof ApiError && error.status === 401)
      void queries.invalidateQueries({ queryKey: SESSION });
  };
  const queries: QueryClient = new QueryClient({
    queryCache: new QueryCache({ onError }),
    mutationCache: new MutationCache({ onError }),
    defaultOptions: {
      queries: { retry: (count, error) => count < 2 && !isRefusal(error) },
    },
  });
  return queries;
}
