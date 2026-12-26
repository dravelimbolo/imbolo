import { Component, computed, inject } from "@angular/core";
import { Router } from "@angular/router";
import { injectMutation, QueryClient } from "@tanstack/angular-query";

import { refreshLanguage, t } from "../api/language";
import { signOut } from "../api/session";
import { Icone } from "../ui";

@Component({
  selector: "app-deconnexion",
  host: { class: "sans-boite" },
  imports: [Icone],
  template: `
    <button
      class="outil"
      type="button"
      [title]="label()"
      [disabled]="leave.isPending()"
      (click)="leave.mutate()"
    >
      <svg appIcone nom="log-out"></svg>
      <span [class.lu]="!leave.isError()">{{ label() }}</span>
    </button>
  `,
})
export class Deconnexion {
  private readonly queries = inject(QueryClient);
  private readonly router = inject(Router);

  protected readonly leave = injectMutation(() => ({
    mutationFn: signOut,
    onSuccess: async () => {
      await this.router.navigateByUrl("/");
      // Rien de ce que cette personne a lu ne doit rester en mémoire.
      await this.queries.resetQueries();
      refreshLanguage();
    },
  }));
  protected readonly label = computed(() =>
    this.leave.isError()
      ? t("Réessayer de se déconnecter")
      : t("Se déconnecter"),
  );
}
