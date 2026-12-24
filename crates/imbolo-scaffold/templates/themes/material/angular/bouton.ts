import { booleanAttribute, computed, Directive, input } from "@angular/core";
import { MatRipple } from "@angular/material/core";

import { classes, type Genre } from "./classes";

@Directive({
  selector: "button[appBouton]",
  hostDirectives: [MatRipple],
  host: {
    "[class]": "look()",
    "[disabled]": "enCours()",
    "[attr.aria-busy]": "enCours()",
  },
})
export class Bouton {
  readonly genre = input<Genre>("principal");
  protected readonly look = computed(() => classes.bouton[this.genre()]);
  /** Empêche un second envoi pendant le premier. */
  readonly enCours = input(false, { transform: booleanAttribute });
}

/** Même apparence qu'un bouton, pour ouvrir une page avec routerLink. */
@Directive({
  selector: "a[appLienBouton]",
  hostDirectives: [MatRipple],
  host: { "[class]": "look()" },
})
export class LienBouton {
  readonly genre = input<Genre>("principal");
  protected readonly look = computed(() => classes.bouton[this.genre()]);
}
