import { Component, {{angular_computed}}input } from "@angular/core";
import { RouterLink } from "@angular/router";
import { injectQuery } from "@tanstack/angular-query";

{{sheet_display_import}}import { t } from "../../../api/language";
{{angular_role_import}}import { Alerte, Icone, LienBouton } from "../../../ui";
import { nameOf } from "./data";
import { itemOf } from "./queries";
{{sheet_imports}}
@Component({
  selector: "app-{{module_kebab}}-{{plural_kebab}}-fiche",
  imports: [Alerte, Icone, LienBouton, RouterLink],
  templateUrl: "./fiche.html",
})
export class Fiche {
  protected readonly t = t;
  protected readonly nameOf = nameOf;
{{angular_sheet_members}}{{angular_sheet_displays}}
  /** Lu dans l'adresse. */
  readonly id = input.required<string>();

  protected readonly path = "/{{module}}/{{plural}}";
{{angular_rights}}  protected readonly found = injectQuery(() => itemOf(this.id()));
}
