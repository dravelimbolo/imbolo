import { call } from "../../../api/call";
import {
{{files_functions}}} from "../../../api/generated";
import { client } from "../../../api/generated/client.gen";
import type { FileInfo } from "../../../api/generated";
import { t } from "../../../api/language";

/** Fichiers joints à un élément, par champ. */
export const files = {
{{files_actions}}};

export type FileField = keyof typeof files;

/** Seules les images reconnues par l'API s'affichent. Le reste se télécharge. */
export const isImage = (file: FileInfo) => file.media_type.startsWith("image/");

/** `version` change après un envoi : le navigateur lit alors le nouveau contenu. */
export const addressOf = (id: string, field: FileField, version: number) =>
  client.buildUrl({
    url: `/{{module}}/{{plural}}/{id}/fichiers/${field}`,
    path: { id },
    query: { version },
  });

/** Envoie le fichier, ou retire celui de l'élément s'il est absent. */
export const change = (
  id: string,
  field: FileField,
  file: File | null,
): Promise<unknown> =>
  file ? files[field].send(id, file) : files[field].remove(id);
