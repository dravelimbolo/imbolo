import {
  MutationCache,
  QueryCache,
  QueryClient,
  QueryClientProvider,
} from "@tanstack/react-query";
import { useState } from "react";
import type { createBrowserRouter } from "react-router";
import { RouterProvider } from "react-router/dom";

import { ApiError } from "../api/call";
import { SESSION } from "./session";

interface Props {
  router: ReturnType<typeof createBrowserRouter>;
}

export function App({ router }: Props) {
  const [queries] = useState(createQueries);
  return (
    <QueryClientProvider client={queries}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  );
}

function createQueries(): QueryClient {
  // Une session terminée ailleurs renvoie à la connexion dès le premier refus.
  const onError = (error: Error) => {
    if (error instanceof ApiError && error.status === 401)
      void queries.invalidateQueries({ queryKey: SESSION });
  };
  const queries: QueryClient = new QueryClient({
    queryCache: new QueryCache({ onError }),
    mutationCache: new MutationCache({ onError }),
    defaultOptions: {
      queries: {
        // Un refus ne change pas en recommençant, une panne parfois.
        retry: (count, error) =>
          count < 2 && !(error instanceof ApiError && isRefusal(error.status)),
      },
    },
  });
  return queries;
}

function isRefusal(status: number): boolean {
  return status >= 400 && status < 500;
}
