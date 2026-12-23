import { Component, computed, input } from "@angular/core";
import { RouterLink } from "@angular/router";
import { injectQuery } from "@tanstack/angular-query";

import { {{display_functions}} } from "../../../api/display";
import { t } from "../../../api/language";
{{angular_role_import}}import { Alerte, EtatVide, LienBouton, Tableau } from "../../../ui";
import { PAGE_SIZE } from "./data";
import { pageOf } from "./queries";

@Component({
  selector: "app-{{module_kebab}}-{{plural_kebab}}-liste",
  imports: [Alerte, EtatVide, LienBouton, RouterLink, Tableau],
  templateUrl: "./liste.html",
})
export class Liste {
  protected readonly t = t;

  /** Lu dans l'adresse. */
  readonly page = input(0, {
    transform: (text: string | undefined) =>
      Math.max(0, Math.trunc(Number(text)) || 0),
  });

  protected readonly path = "/{{module}}/{{plural}}";
{{angular_displays}}  protected readonly list = injectQuery(() => pageOf(this.page()));
{{angular_can_write}}  protected readonly items = computed(() => this.list.data()?.items ?? []);
  protected readonly pages = computed(() =>
    Math.ceil((this.list.data()?.total ?? 0) / PAGE_SIZE),
  );
}
