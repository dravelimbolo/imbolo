import { Component } from "@angular/core";
import { RouterLink } from "@angular/router";

import { LienBouton } from "../ui";

@Component({
  selector: "app-introuvable",
  imports: [LienBouton, RouterLink],
  template: `
    <h1>Page introuvable</h1>
    <p>Cette adresse ne correspond à aucune page.</p>
    <div class="actions">
      <a appLienBouton routerLink="/">Revenir à l'accueil</a>
    </div>
  `,
})
export class Introuvable {}
