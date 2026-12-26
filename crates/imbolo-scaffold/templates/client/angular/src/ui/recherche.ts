import { Component, input } from "@angular/core";

import { t } from "../api/language";
import { Icone } from "./icone";

/** Texte à chercher dans une liste. */
@Component({
  selector: "app-recherche",
  host: { class: "loupe" },
  imports: [Icone],
  template: `
    <input
      id="search"
      name="search"
      type="search"
      autocomplete="off"
      [value]="valeur() ?? ''"
      [attr.aria-label]="libelle()"
      [placeholder]="libelle()"
    />
    <button type="submit" [attr.aria-label]="t('Rechercher')">
      <svg appIcone nom="search"></svg>
    </button>
  `,
})
export class Recherche {
  protected readonly t = t;
  readonly libelle = input.required<string>();
  readonly valeur = input<string>();
}
