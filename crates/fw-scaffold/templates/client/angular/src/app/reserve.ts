import { Component, effect, inject } from "@angular/core";
import { Router, RouterOutlet } from "@angular/router";

import { Alerte } from "../ui";
import { injectSession } from "./session";

/** Écrans réservés aux personnes connectées. */
@Component({
  selector: "app-reserve",
  imports: [Alerte, RouterOutlet],
  template: `
    @if (session.isPending()) {
      <p role="status">Chargement…</p>
    } @else if (session.error(); as error) {
      <app-alerte genre="erreur">{{ error.message }}</app-alerte>
    } @else if (session.data()) {
      <router-outlet />
    }
  `,
})
export class Reserve {
  protected readonly session = injectSession();

  constructor() {
    const router = inject(Router);
    effect(() => {
      if (this.session.data() !== null) return;
      const queryParams = { suite: router.url };
      void router.navigate(["/auth/connexion"], {
        queryParams,
        replaceUrl: true,
      });
    });
  }
}
