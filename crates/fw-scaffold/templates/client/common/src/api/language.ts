/** Langue des écrans et traduction de leurs textes. */

import { languages, translations } from "../generated/translations";

/** Langue de la page, la même que celle des réponses de l'API. */
export const language = choose(document.cookie, navigator.languages);
document.documentElement.lang = language;

/** Le cookie d'abord, puis le navigateur, puis la première langue du projet. */
export function choose(
  cookies: string,
  accepted: readonly string[],
  known = languages,
): string {
  const find = (code = "") =>
    known.find((name) => name.toLowerCase() === code.toLowerCase());
  const chosen = /(?:^|; )langue=([^;]*)/.exec(cookies)?.[1];
  // `en-GB` convient à `en`.
  const names = accepted.flatMap((name) => [name, name.split("-")[0]]);
  const found = [chosen, ...names].map(find).find(Boolean);
  return found ?? known[0] ?? "fr";
}

/** Recharge la page si une connexion a changé la langue : les textes sont fixés au chargement. */
export function refreshLanguage(): void {
  if (choose(document.cookie, navigator.languages) !== language)
    window.location.reload();
}

/**
 * Traduit un texte écrit dans le code. Sans traduction, il reste tel quel.
 * `t("Modifier l'élément {id}", { id })` place une valeur. Ne jamais traduire une donnée.
 */
export function t(
  text: string,
  values: Record<string, string | number> = {},
): string {
  const found = translations[language]?.[text] ?? text;
  return found.replace(/\{([^{}]+)\}/g, (whole, name: string) =>
    String(values[name] ?? whole),
  );
}
