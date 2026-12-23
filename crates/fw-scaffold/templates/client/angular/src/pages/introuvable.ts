import { Component } from "@angular/core";
import { RouterLink } from "@angular/router";

import { t } from "../api/language";
import { LienBouton } from "../ui";

@Component({
  selector: "app-introuvable",
  imports: [LienBouton, RouterLink],
  template: `
    <h1>{{ t("Page introuvable") }}</h1>
    <p>{{ t("Cette adresse ne correspond à aucune page.") }}</p>
    <div class="actions">
      <a appLienBouton routerLink="/">{{ t("Revenir à l'accueil") }}</a>
    </div>
  `,
})
export class Introuvable {
  protected readonly t = t;
}
