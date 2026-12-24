import { Component } from "@angular/core";
import { RouterLink } from "@angular/router";
import { injectMutation } from "@tanstack/angular-query";

import { askForLink } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { sent, text } from "../../api/form";
import { t } from "../../api/language";
import { Alerte, Bouton, Champ } from "../../ui";
import { MessageEnvoye } from "./message-envoye";

@Component({
  selector: "app-mot-de-passe-oublie",
  imports: [Alerte, Bouton, Champ, MessageEnvoye, RouterLink],
  templateUrl: "./mot-de-passe-oublie.html",
})
export class MotDePasseOublie {
  protected readonly t = t;

  protected readonly fieldsOf = fieldsOf;
  protected readonly ask = injectMutation(() => ({
    mutationFn: (form: FormData) => askForLink(text(form, "email")),
  }));

  protected submit(event: Event): void {
    this.ask.mutate(sent(event));
  }
}
