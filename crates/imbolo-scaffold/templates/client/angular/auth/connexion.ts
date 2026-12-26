import { Component, computed, inject } from "@angular/core";
import { Router, RouterLink } from "@angular/router";
import {
  injectMutation,
  injectQuery,
  QueryClient,
} from "@tanstack/angular-query";

import { nextPage, registration, signIn } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { optionalText, sent, text } from "../../api/form";
import { refreshLanguage, t } from "../../api/language";
import { SESSION } from "../../app/session";
import { sendsMessages } from "../../generated/settings";
import { Alerte, Bouton, Champ, Code } from "../../ui";

@Component({
  selector: "app-connexion",
  imports: [Alerte, Bouton, Champ, Code, RouterLink],
  templateUrl: "./connexion.html",
})
export class Connexion {
  protected readonly t = t;

  private readonly queries = inject(QueryClient);
  private readonly router = inject(Router);

  protected readonly sendsMessages = sendsMessages;
  protected readonly registered = injectQuery(() => registration);
  protected readonly enter = injectMutation(() => ({
    mutationFn: (form: FormData) =>
      signIn({
        email: text(form, "email"),
        password: text(form, "password"),
        code: optionalText(form, "code"),
      }),
    onSuccess: async (session) => {
      // Une session expirée a pu laisser les données d'une autre personne.
      this.queries.removeQueries({
        predicate: ({ queryKey }) => queryKey[0] !== SESSION[0],
      });
      this.queries.setQueryData(SESSION, session);
      const { searchParams } = new URL(this.router.url, window.location.origin);
      await this.router.navigateByUrl(nextPage(searchParams), {
        replaceUrl: true,
      });
      refreshLanguage();
    },
  }));
  protected readonly errors = computed(() => fieldsOf(this.enter.error()));

  protected submit(event: Event): void {
    this.enter.mutate(sent(event));
  }
}
