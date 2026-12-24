/** Copie un texte. Rend faux et sélectionne l'élément si le navigateur refuse. */
export async function copy(text: string, source: Element): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    window.getSelection()?.selectAllChildren(source);
    return false;
  }
}

/** Durée d'affichage de la confirmation, en millisecondes. */
export const SHOWN = 2200;

/** `echec` : le texte est sélectionné, la personne le copie elle-même. */
export type Outcome = "repos" | "reussite" | "echec";
