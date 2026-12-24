import { ref } from "vue";

let next = "";

/** Message affiché en haut de la page. */
export const notice = ref("");

/** Prépare le message de la page suivante. */
export function announce(message: string): void {
  next = message;
}

/** Appelé par le routeur à chaque changement de page. */
export function turnPage(): void {
  notice.value = next;
  next = "";
}
