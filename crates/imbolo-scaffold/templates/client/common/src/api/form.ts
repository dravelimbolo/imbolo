/** Lecture d'un formulaire. Les règles sont vérifiées par l'API. */

import { instantInput } from "./display";

export function text(form: FormData, name: string): string {
  const value = form.get(name);
  return typeof value === "string" ? value : "";
}

/** Un champ facultatif vide est absent. */
export function optionalText(form: FormData, name: string): string | null {
  return text(form, name) || null;
}

/** Une saisie qui n'est pas un nombre devient null, que l'API refuse en nommant le champ. */
export function integer(form: FormData, name: string): number {
  return text(form, name) === "" ? NaN : Number(text(form, name));
}

export function optionalInteger(form: FormData, name: string): number | null {
  return text(form, name) === "" ? null : integer(form, name);
}

/** Cases cochées sous le même nom. */
export function integers(form: FormData, name: string): number[] {
  return form.getAll(name).map(Number);
}

/**
 * Heure saisie dans le fuseau du navigateur, envoyée en UTC. Une heure supprimée ou
 * répétée par un changement d'heure part telle quelle : l'API la refuse et l'explique.
 */
export function instant(form: FormData, name: string): string {
  const local = text(form, name);
  const moment = new Date(local);
  if (Number.isNaN(moment.getTime())) return local;
  const minutes = [-60, -30, 0, 30, 60];
  const same = minutes.filter((shift) => {
    const other = new Date(moment.getTime() + shift * 60_000).toISOString();
    return instantInput(other) === local.replace(/:00$/, "");
  });
  const isOnlyOne = same.length === 1 && same[0] === 0;
  return isOnlyOne ? moment.toISOString().replace(".000Z", "Z") : local;
}

export function optionalInstant(form: FormData, name: string): string | null {
  return text(form, name) === "" ? null : instant(form, name);
}

export function flag(form: FormData, name: string): boolean {
  return form.has(name);
}

export function optionalFlag(form: FormData, name: string): boolean | null {
  const value = text(form, name);
  return value === "" ? null : value === "true";
}

/** Fichier choisi dans un formulaire, ou null. */
export function chosenFile(form: HTMLFormElement, name: string): File | null {
  const input = form.elements.namedItem(name);
  return input instanceof HTMLInputElement ? (input.files?.[0] ?? null) : null;
}

/** Saisies d'un formulaire, dont le navigateur n'envoie plus rien lui-même. */
export function sent(event: Event): FormData {
  event.preventDefault();
  return new FormData(event.currentTarget as HTMLFormElement);
}
