import { booleanAttribute, Directive, input } from "@angular/core";

/** Un seul bouton principal par page. */
type Genre = "principal" | "secondaire" | "danger" | "discret";

@Directive({
  selector: "button[appBouton]",
  host: {
    "[class]": "'bouton bouton-' + genre()",
    "[disabled]": "enCours()",
    "[attr.aria-busy]": "enCours()",
  },
})
export class Bouton {
  readonly genre = input<Genre>("principal");
  /** Empêche un second envoi pendant le premier. */
  readonly enCours = input(false, { transform: booleanAttribute });
}

/** Même apparence qu'un bouton, pour ouvrir une page avec routerLink. */
@Directive({
  selector: "a[appLienBouton]",
  host: { "[class]": "'bouton bouton-' + genre()" },
})
export class LienBouton {
  readonly genre = input<Genre>("principal");
}
