import { Component, computed, input } from "@angular/core";

import planche from "./icones.svg";

/** Dessin de Lucide. Il accompagne un texte et n'est jamais lu. */
@Component({
  selector: "svg[appIcone]",
  host: { class: "icone", "aria-hidden": "true" },
  template: `<svg:use [attr.href]="address()" />`,
})
export class Icone {
  readonly nom = input<string>();
  protected readonly address = computed(
    () => `${planche}#${this.nom() ?? "layers"}`,
  );
}
