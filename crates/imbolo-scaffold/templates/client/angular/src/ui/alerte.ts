import { Component, input } from "@angular/core";

import { t } from "../api/language";
import { classes } from "./classes";

@Component({
  selector: "app-alerte",
  host: {
    "[class]": "classes.alerte[genre()]",
    "[attr.role]": "genre() === 'erreur' ? 'alert' : 'status'",
  },
  template: `
    <strong>{{
      genre() === "erreur" ? t("À corriger") : t("C'est fait")
    }}</strong>
    <p class="message"><ng-content /></p>
  `,
})
export class Alerte {
  protected readonly t = t;

  protected readonly classes = classes;
  readonly genre = input.required<"erreur" | "succes">();
}
