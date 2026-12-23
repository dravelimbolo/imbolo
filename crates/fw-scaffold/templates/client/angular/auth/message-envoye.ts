import { Component } from "@angular/core";
import { RouterLink } from "@angular/router";

import { LienBouton } from "../../ui";

/** Même réponse que le compte existe ou non : rien n'est révélé. */
@Component({
  selector: "app-message-envoye",
  host: { class: "sans-boite" },
  imports: [LienBouton, RouterLink],
  template: `
    <h1>Consultez vos messages</h1>
    <p role="status">
      Si cette adresse peut être utilisée, un lien valable une heure vient
      d'être envoyé.
    </p>
    <p>Rien reçu ? Regardez dans les courriers indésirables.</p>
    <div class="actions">
      <a appLienBouton routerLink="/auth/connexion" genre="secondaire">
        Revenir à la connexion
      </a>
    </div>
  `,
})
export class MessageEnvoye {}
