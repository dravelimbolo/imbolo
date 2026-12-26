import { call } from "../../../api/call";
import {
{{files_functions}}} from "../../../api/generated";
import { client } from "../../../api/generated/client.gen";
import type { FileInfo } from "../../../api/generated";
import { t } from "../../../api/language";
import type { Item } from "./data";

/** Fichiers joints à un élément, par champ. */
export const files = {
{{files_actions}}};

export type FileField = keyof typeof files;

/** Seules les images reconnues par l'API s'affichent. Le reste se télécharge. */
export const isImage = (file: FileInfo) => file.media_type.startsWith("image/");

/** Change après un envoi : une liste relue montre alors la nouvelle image. */
let changed = Date.now();

/** Adresse de l'image d'un élément, si son fichier en est une. */
export const pictureOf = (item: Item): string | undefined => {
  const file = item.{{file_name}};
  if (!file || !isImage(file)) return undefined;
  return addressOf(item.id.toString(), "{{file_name}}", changed);
};

/** `version` change après un envoi : le navigateur lit alors le nouveau contenu. */
export const addressOf = (id: string, field: FileField, version: number) =>
  client.buildUrl({
    url: `/{{module}}/{{plural}}/{id}/fichiers/${field}`,
    path: { id },
    query: { version },
  });

/** Envoie le fichier, ou retire celui de l'élément s'il est absent. */
export async function change(
  id: string,
  field: FileField,
  file: File | null,
): Promise<void> {
  await (file ? files[field].send(id, file) : files[field].remove(id));
  changed = Date.now();
}
