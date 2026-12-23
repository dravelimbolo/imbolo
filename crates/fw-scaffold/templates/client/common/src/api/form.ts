/** Lecture d'un formulaire. Les règles sont vérifiées par l'API. */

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

export function flag(form: FormData, name: string): boolean {
  return form.has(name);
}

export function optionalFlag(form: FormData, name: string): boolean | null {
  const value = text(form, name);
  return value === "" ? null : value === "true";
}

/** Saisies d'un formulaire, dont le navigateur n'envoie plus rien lui-même. */
export function sent(event: Event): FormData {
  event.preventDefault();
  return new FormData(event.currentTarget as HTMLFormElement);
}
