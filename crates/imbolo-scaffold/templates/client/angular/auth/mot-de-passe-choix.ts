import { Component, computed, inject, input } from "@angular/core";
import { Router, RouterLink } from "@angular/router";
import { injectMutation, injectQuery } from "@tanstack/angular-query";

import { choosePassword, registration } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { sent, text } from "../../api/form";
import { t } from "../../api/language";
import type { Notice } from "../../app/screen";
import { Alerte, Bouton, Champ, LienBouton } from "../../ui";

/** Ouverte par le lien d'un message. Le jeton sert à l'envoi, pas à l'ouverture. */
@Component({
  selector: "app-mot-de-passe-choix",
  imports: [Alerte, Bouton, Champ, LienBouton, RouterLink],
  templateUrl: "./mot-de-passe-choix.html",
})
export class MotDePasseChoix {
  protected readonly t = t;

  private readonly router = inject(Router);

  /** Lu dans l'adresse. */
  readonly jeton = input("");

  protected readonly registered = injectQuery(() => registration);
  protected readonly choose = injectMutation(() => ({
    mutationFn: (form: FormData) =>
      choosePassword(this.jeton(), text(form, "password")),
    onSuccess: async () => {
      const notice = t(
        "Le mot de passe est enregistré. Connectez-vous avec lui.",
      );
      const state: Notice = { notice };
      await this.router.navigateByUrl("/auth/connexion", {
        state,
        replaceUrl: true,
      });
    },
  }));
  protected readonly fieldError = computed(
    () => fieldsOf(this.choose.error()).password,
  );

  protected submit(event: Event): void {
    this.choose.mutate(sent(event));
  }
}
