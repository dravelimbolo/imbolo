import { Component, input } from "@angular/core";

import { classes } from "./classes";

/** Contient thead et tbody. Sur un petit écran, le tableau défile dans son cadre. */
@Component({
  selector: "app-tableau",
  host: {
    "[class]": "classes.cadre",
    role: "region",
    tabindex: "0",
    "[attr.aria-label]": "legende()",
  },
  template: `
    <table [class]="classes.tableau">
      <caption>
        {{
          legende()
        }}
      </caption>
      <ng-content />
    </table>
  `,
})
export class Tableau {
  protected readonly classes = classes;
  readonly legende = input.required<string>();
}
