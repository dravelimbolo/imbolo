import { Component, input } from "@angular/core";

/** Contient thead et tbody. Sur un petit écran, le tableau défile dans son cadre. */
@Component({
  selector: "app-tableau",
  host: {
    class: "tableau",
    role: "region",
    tabindex: "0",
    "[attr.aria-label]": "legende()",
  },
  template: `
    <table>
      <caption>{{ legende() }}</caption>
      <ng-content />
    </table>
  `,
})
export class Tableau {
  readonly legende = input.required<string>();
}
