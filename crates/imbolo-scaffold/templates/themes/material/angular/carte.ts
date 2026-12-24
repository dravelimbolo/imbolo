import { Component, input } from "@angular/core";
import { MatCard, MatCardContent } from "@angular/material/card";

@Component({
  selector: "app-carte",
  imports: [MatCard, MatCardContent],
  template: `
    <mat-card appearance="outlined">
      <mat-card-content class="carte-contenu">
        <h2>{{ titre() }}</h2>
        <ng-content />
      </mat-card-content>
    </mat-card>
  `,
})
export class Carte {
  readonly titre = input.required<string>();
}
