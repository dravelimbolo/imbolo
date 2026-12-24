import {
  MutationCache,
  QueryCache,
  QueryClient,
  QueryClientProvider,
} from "@tanstack/react-query";
import { useState } from "react";
import type { createBrowserRouter } from "react-router";
import { RouterProvider } from "react-router/dom";

import { ApiError, isRefusal } from "../api/call";
import { Theme } from "../ui/Theme";
import { SESSION } from "./session";

interface Props {
  router: ReturnType<typeof createBrowserRouter>;
}

export function App({ router }: Props) {
  const [queries] = useState(createQueries);
  return (
    <QueryClientProvider client={queries}>
      <Theme>
        <RouterProvider router={router} />
      </Theme>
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
        retry: (count, error) => count < 2 && !isRefusal(error),
      },
    },
  });
  return queries;
}
