import { Component } from "@angular/core";

import { t } from "../api/language";

/** Remplace un écran qui n'a pas pu s'ouvrir. */
@Component({
  selector: "app-erreur",
  host: { class: "sans-boite" },
  template: `
    <h1>{{ t("Cette page n'a pas pu s'afficher") }}</h1>
    <p>
      {{
        t(
          "Recharger la page suffit souvent, par exemple après une mise à jour."
        )
      }}
    </p>
    <div class="actions">
      <!-- Un vrai chargement, et non une navigation interne. -->
      <a class="bouton bouton-principal" [href]="address">{{
        t("Recharger la page")
      }}</a>
    </div>
  `,
})
export class Erreur {
  protected readonly t = t;

  protected readonly address = window.location.href;
}
