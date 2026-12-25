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

/** Comme `withCurrent`, pour plusieurs éléments déjà enregistrés. */
export function withLinked(
  choices: readonly Choice[] = [],
  ids: readonly number[] = [],
  labels: readonly string[] = [],
): readonly Choice[] {
  const known = new Set(choices.map((choice) => choice.id));
  const linked = ids.map((id, index) => ({
    id,
    label: labels[index] ?? id.toString(),
  }));
  return [...linked.filter(({ id }) => !known.has(id)), ...choices];
}
