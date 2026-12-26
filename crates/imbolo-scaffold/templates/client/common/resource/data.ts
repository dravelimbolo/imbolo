import { call, callList } from "../../../api/call";
import type { Parameters } from "../../../api/criteria";
{{name_import}}import { {{form_imports}} } from "../../../api/form";
import {
  delete{{Sdk}}ById,
  get{{Sdk}},
  get{{Sdk}}ById,
{{choices_functions}}  post{{Sdk}},
  put{{Sdk}}ById,
} from "../../../api/generated";
import type {
  Get{{Sdk}}ByIdResponses,
  Post{{Sdk}}Data,
} from "../../../api/generated";

export type Item = Get{{Sdk}}ByIdResponses[200];
export type ItemInput = Post{{Sdk}}Data["body"];

/** Nom d'un élément, montré dans la liste et sur sa fiche. */
export const nameOf = (item: Item): string => {{item_name}};

export const PAGE_SIZE = 20;

/** Paramètres qui réduisent la liste. */
export const FILTERS = [{{client_filters}}];

/** `parameters` vient de l'adresse : l'API vérifie les valeurs. */
export const list = (parameters: Parameters) => {
  const query: object = { ...parameters, size: PAGE_SIZE };
  return callList(get{{Sdk}}({ query }));
};

export const find = (id: string) =>
  call(get{{Sdk}}ById({ path: { id } }));

/** Sans identifiant, crée l'élément. */
export const save = (id: string | undefined, body: ItemInput) =>
  call<Item>(
    id === undefined
      ? post{{Sdk}}({ body })
      : put{{Sdk}}ById({ path: { id }, body }),
  );

{{client_choices}}export const remove = (id: string) =>
  call<unknown>(delete{{Sdk}}ById({ path: { id } }));

export const read = (form: FormData): ItemInput => ({
{{form_fields}}});
