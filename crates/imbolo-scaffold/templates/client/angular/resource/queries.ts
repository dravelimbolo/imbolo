import { queryOptions } from "@tanstack/angular-query";

import type { Parameters } from "../../../api/criteria";
import { {{choices_import}}find, list } from "./data";

/** Début des clés de cette ressource : l'invalider relit la liste et les éléments. */
export const KEY = ["{{module}}", "{{plural}}"];

export const pageOf = (parameters: Parameters) =>
  queryOptions({
    queryKey: [...KEY, "page", parameters],
    queryFn: () => list(parameters),
  });

export const itemOf = (id: string) =>
  queryOptions({ queryKey: [...KEY, "item", id], queryFn: () => find(id) });
{{choices_query}}