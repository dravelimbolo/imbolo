/** Nombre de chiffres du code donné par le téléphone. */
export const LENGTH = 6;

/** Chiffres d'une saisie ou d'un collage : « 123 456 » donne « 123456 ». */
export function digitsOf(text: string): string {
  return text.replace(/\D/g, "").slice(0, LENGTH);
}

/** Contenu des cases. `active` désigne celle du prochain chiffre. */
export function boxesOf(code: string) {
  const place = Math.min(code.length, LENGTH - 1);
  return Array.from({ length: LENGTH }, (_, rank) => ({
    rank,
    digit: code[rank] ?? "",
    active: rank === place,
  }));
}

/** Garde le curseur après le dernier chiffre, comme les cases le montrent. */
export function moveToEnd({ target }: { target: EventTarget | null }): void {
  if (target instanceof HTMLInputElement)
    target.setSelectionRange(target.value.length, target.value.length);
}
