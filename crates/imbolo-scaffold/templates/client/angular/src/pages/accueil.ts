import { Component } from "@angular/core";

import { t } from "../api/language";

@Component({
  selector: "app-accueil",
  template: `
    <h1>{{ t("Bienvenue") }}</h1>
    <p>
      {{
        t("Cette page se modifie dans {fichier}.", {
          fichier: "client/src/pages/accueil.ts",
        })
      }}
    </p>
  `,
})
export class Accueil {
  protected readonly t = t;
}
