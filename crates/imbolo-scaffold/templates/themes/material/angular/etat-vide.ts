import { Component, input } from "@angular/core";
import { MatCard, MatCardContent } from "@angular/material/card";

@Component({
  selector: "app-etat-vide",
  imports: [MatCard, MatCardContent],
  template: `
    <mat-card appearance="outlined">
      <mat-card-content class="carte-contenu">
        <h2>{{ titre() }}</h2>
        <p>{{ message() }}</p>
        <!-- Action qui remplit la liste. -->
        <ng-content />
      </mat-card-content>
    </mat-card>
  `,
})
export class EtatVide {
  readonly titre = input.required<string>();
  readonly message = input.required<string>();
}
