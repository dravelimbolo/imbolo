import { Component, input } from "@angular/core";

import { classes } from "./classes";

@Component({
  selector: "app-alerte",
  host: {
    "[class]": "classes.alerte[genre()]",
    "[attr.role]": "genre() === 'erreur' ? 'alert' : 'status'",
  },
  template: `
    <strong>{{ genre() === "erreur" ? "À corriger" : "C'est fait" }}</strong>
    <p class="message"><ng-content /></p>
  `,
})
export class Alerte {
  protected readonly classes = classes;
  readonly genre = input.required<"erreur" | "succes">();
}
