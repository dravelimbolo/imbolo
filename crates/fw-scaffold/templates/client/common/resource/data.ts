import { call, callList } from "../../../api/call";
import { {{form_imports}} } from "../../../api/form";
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

export const PAGE_SIZE = 20;

/** `page` commence à 0. */
export const list = (page: number) =>
  callList(get{{Sdk}}({ query: { page, size: PAGE_SIZE } }));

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
