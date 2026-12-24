import { Component, computed, inject, input } from "@angular/core";
import { Router, RouterLink } from "@angular/router";
import {
  injectMutation,
  injectQuery,
  QueryClient,
} from "@tanstack/angular-query";

import { {{display_functions}} } from "../../../api/display";
import { t } from "../../../api/language";
import type { Notice } from "../../../app/screen";
import { Alerte, Bouton, LienBouton } from "../../../ui";
import { remove } from "./data";
import { itemOf, KEY } from "./queries";

@Component({
  selector: "app-{{module_kebab}}-{{plural_kebab}}-suppression",
  imports: [Alerte, Bouton, LienBouton, RouterLink],
  templateUrl: "./suppression.html",
})
export class Suppression {
  protected readonly t = t;

  private readonly queries = inject(QueryClient);
  private readonly router = inject(Router);

  /** Lu dans l'adresse. */
  readonly id = input.required<string>();

  protected readonly path = "/{{module}}/{{plural}}";
{{angular_displays}}  protected readonly found = injectQuery(() => itemOf(this.id()));
  protected readonly send = injectMutation(() => ({
    mutationFn: () => remove(this.id()),
    onSuccess: async () => {
      const { queryKey } = itemOf(this.id());
      const state: Notice = { notice: t("L'élément est supprimé.") };
      await this.router.navigateByUrl(this.path, { state });
      this.queries.removeQueries({ queryKey });
      await this.queries.invalidateQueries({ queryKey: KEY });
    },
  }));
  protected readonly problem = computed(
    () => this.send.error() ?? this.found.error(),
  );
}
