import { Component, inject } from "@angular/core";
import { Router } from "@angular/router";
import { injectMutation, QueryClient } from "@tanstack/angular-query";

import { refreshLanguage, t } from "../api/language";
import { signOut } from "../api/session";
import { Bouton } from "../ui";

@Component({
  selector: "app-deconnexion",
  imports: [Bouton],
  template: `
    <button
      appBouton
      genre="discret"
      type="button"
      [enCours]="leave.isPending()"
      (click)="leave.mutate()"
    >
      {{
        leave.isError() ? t("Réessayer de se déconnecter") : t("Se déconnecter")
      }}
    </button>
  `,
})
export class Deconnexion {
  protected readonly t = t;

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
}
