import { Component, computed, inject, input } from "@angular/core";
import { Router, RouterLink } from "@angular/router";
import {
  injectMutation,
  injectQuery,
  QueryClient,
} from "@tanstack/angular-query";

{{errors_import}}{{input_import}}import { sent } from "../../../api/form";
import { t } from "../../../api/language";
import type { Notice } from "../../../app/screen";
import { Alerte, Bouton, {{components_import}}Icone, LienBouton } from "../../../ui";
import { read, save } from "./data";
import { {{choices_of}}itemOf, KEY } from "./queries";

/** Ajout ou modification, selon la présence d'un identifiant dans l'adresse. */
@Component({
  selector: "app-{{module_kebab}}-{{plural_kebab}}-formulaire",
  imports: [Alerte, Bouton, {{components_import}}Icone, LienBouton, RouterLink],
  templateUrl: "./formulaire.html",
})
export class Formulaire {
  protected readonly t = t;

  private readonly queries = inject(QueryClient);
  private readonly router = inject(Router);

  /** Lu dans l'adresse. */
  readonly id = input<string>();

  protected readonly path = "/{{module}}/{{plural}}";
{{angular_input}}  protected readonly isNew = computed(() => this.id() === undefined);
  protected readonly found = injectQuery(() => ({
    ...itemOf(this.id() ?? ""),
    enabled: !this.isNew(),
  }));
{{angular_choices}}  // Modifier une valeur gardée en mémoire effacerait les changements d'une autre personne.
  protected readonly isLoading = computed(
    () => !this.isNew() && !this.found.isFetchedAfterMount(),
  );
  protected readonly send = injectMutation(() => ({
    mutationFn: (form: FormData) => save(this.id(), read(form)),
    onSuccess: async () => {
      await this.queries.invalidateQueries({ queryKey: KEY });
      const notice = this.isNew()
        ? t("L'élément est créé.")
        : t("Les modifications sont enregistrées.");
      const state: Notice = { notice };
      await this.router.navigateByUrl(this.path, { state });
    },
  }));
{{angular_errors}}
  protected submit(event: Event): void {
    this.send.mutate(sent(event));
  }
}
