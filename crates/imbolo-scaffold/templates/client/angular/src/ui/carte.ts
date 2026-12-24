import { Component, input } from "@angular/core";

import { classes } from "./classes";

@Component({
  selector: "app-carte",
  host: { "[class]": "classes.carte" },
  template: `
    <h2 [class]="classes.titre">{{ titre() }}</h2>
    <ng-content />
  `,
})
export class Carte {
  protected readonly classes = classes;
  readonly titre = input.required<string>();
}
