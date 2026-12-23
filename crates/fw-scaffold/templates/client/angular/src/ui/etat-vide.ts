import { Component, input } from "@angular/core";

@Component({
  selector: "app-etat-vide",
  host: { class: "etat-vide" },
  template: `
    <h2>{{ titre() }}</h2>
    <p>{{ message() }}</p>
    <!-- Action qui remplit la liste. -->
    <ng-content />
  `,
})
export class EtatVide {
  readonly titre = input.required<string>();
  readonly message = input.required<string>();
}
