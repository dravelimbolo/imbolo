import { Component, computed, inject } from "@angular/core";
import { Router, RouterLink } from "@angular/router";
import { injectMutation } from "@tanstack/angular-query";

import { register } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { sent, text } from "../../api/form";
import { t } from "../../api/language";
import type { Notice } from "../../app/screen";
import { sendsMessages } from "../../generated/settings";
import { Alerte, Bouton, Champ } from "../../ui";
import { MessageEnvoye } from "./message-envoye";

@Component({
  selector: "app-inscription",
  imports: [Alerte, Bouton, Champ, MessageEnvoye, RouterLink],
  templateUrl: "./inscription.html",
})
export class Inscription {
  protected readonly t = t;

  private readonly router = inject(Router);

  protected readonly sendsMessages = sendsMessages;
  protected readonly create = injectMutation(() => ({
    mutationFn: (form: FormData) => {
      const email = text(form, "email");
      const password = text(form, "password");
      return register(sendsMessages ? { email } : { email, password });
    },
    onSuccess: async () => {
      if (sendsMessages) return;
      const state: Notice = {
        notice: t("Le compte est créé. Connectez-vous."),
      };
      await this.router.navigateByUrl("/auth/connexion", { state });
    },
  }));
  protected readonly errors = computed(() => fieldsOf(this.create.error()));

  protected submit(event: Event): void {
    this.create.mutate(sent(event));
  }
}
