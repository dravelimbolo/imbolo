import { Component, input } from "@angular/core";

import { classes } from "./classes";

@Component({
  selector: "app-etat-vide",
  host: { "[class]": "classes.etatVide" },
  template: `
    <h2 [class]="classes.titre">{{ titre() }}</h2>
    <p>{{ message() }}</p>
    <!-- Action qui remplit la liste. -->
    <ng-content />
  `,
})
export class EtatVide {
  protected readonly classes = classes;
  readonly titre = input.required<string>();
  readonly message = input.required<string>();
}
