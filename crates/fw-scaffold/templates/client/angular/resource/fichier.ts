import { Component, computed, inject, input } from "@angular/core";
import { RouterLink } from "@angular/router";
import {
  injectMutation,
  injectQuery,
  QueryClient,
} from "@tanstack/angular-query";

import { chosenFile } from "../../../api/form";
import { t } from "../../../api/language";
{{angular_role_import}}import { Alerte, Apercu, Bouton, Fichier, LienBouton } from "../../../ui";
import { addressOf, change, type FileField, files, isImage } from "./fichiers";
import { itemOf, KEY } from "./queries";

@Component({
  selector: "app-{{module_kebab}}-{{plural_kebab}}-fichier",
  imports: [Alerte, Apercu, Bouton, Fichier, LienBouton, RouterLink],
  templateUrl: "./fichier.html",
})
export class EcranFichier {
  protected readonly t = t;
  protected readonly files = files;
  protected readonly isImage = isImage;

  private readonly queries = inject(QueryClient);

  /** Lu dans l'adresse. */
  readonly id = input.required<string>();
  /** Donné par la route. */
  readonly champ = input.required<FileField>();

  protected readonly path = "/{{module}}/{{plural}}";
{{angular_can_write}}  protected readonly found = injectQuery(() => itemOf(this.id()));
  protected readonly file = computed(() => this.found.data()?.[this.champ()]);
  protected readonly address = computed(() =>
    addressOf(this.id(), this.champ(), this.found.dataUpdatedAt()),
  );
  protected readonly send = injectMutation(() => ({
    mutationFn: (file: File | null) => change(this.id(), this.champ(), file),
    onSuccess: () => this.queries.invalidateQueries({ queryKey: KEY }),
  }));
  protected readonly problem = computed(
    () => this.send.error() ?? this.found.error(),
  );

  protected submit(event: Event): void {
    event.preventDefault();
    const form = event.currentTarget as HTMLFormElement;
    const file = chosenFile(form, "fichier");
    if (file) this.send.mutate(file, { onSuccess: () => form.reset() });
  }
}
