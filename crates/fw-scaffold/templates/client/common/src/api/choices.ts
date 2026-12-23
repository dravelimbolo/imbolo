/** Listes de choix d'un formulaire. */

/** Élément proposé, avec l'identifiant à enregistrer. */
export interface Choice {
  id: number;
  label: string;
}

/**
 * Ajoute l'élément déjà enregistré s'il manque : pendant le chargement, ou après un refus,
 * enregistrer ne doit pas changer un lien sans le dire.
 */
export function withCurrent(
  choices: readonly Choice[] = [],
  id?: number | null,
  label?: string | null,
): readonly Choice[] {
  if (id == null || choices.some((choice) => choice.id === id)) return choices;
  return [{ id, label: label ?? id.toString() }, ...choices];
}
