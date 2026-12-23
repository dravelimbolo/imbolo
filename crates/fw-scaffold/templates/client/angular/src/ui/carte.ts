import { Component, input } from "@angular/core";

@Component({
  selector: "app-carte",
  host: { class: "carte" },
  template: `
    <h2>{{ titre() }}</h2>
    <ng-content />
  `,
})
export class Carte {
  readonly titre = input.required<string>();
}
