import { queryOptions } from "@tanstack/angular-query";

import { {{choices_import}}find, list } from "./data";

/** Début des clés de cette ressource : l'invalider relit la liste et les éléments. */
export const KEY = ["{{module}}", "{{plural}}"];

export const pageOf = (page: number) =>
  queryOptions({
    queryKey: [...KEY, "page", page],
    queryFn: () => list(page),
  });

export const itemOf = (id: string) =>
  queryOptions({ queryKey: [...KEY, "item", id], queryFn: () => find(id) });
{{choices_query}}