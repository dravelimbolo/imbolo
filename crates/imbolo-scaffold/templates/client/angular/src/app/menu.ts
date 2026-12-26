import { NgTemplateOutlet } from "@angular/common";
import { Component, computed, inject } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { Router, RouterLink, RouterLinkActive } from "@angular/router";
import { map } from "rxjs";

import { t } from "../api/language";
import { canAdminister, canOpen } from "../api/session";
import { accounts, screens } from "../generated/screens";
import { Icone } from "../ui";
import { Deconnexion } from "./deconnexion";
import { splitMenu } from "./sections";
import { injectSession } from "./session";

@Component({
  selector: "app-menu",
  host: { class: "sans-boite" },
  imports: [Deconnexion, Icone, NgTemplateOutlet, RouterLink, RouterLinkActive],
  templateUrl: "./menu.html",
})
export class Menu {
  protected readonly t = t;

  private readonly router = inject(Router);
  protected readonly address = toSignal(
    this.router.events.pipe(map(() => this.router.url)),
    { initialValue: this.router.url },
  );
  protected readonly session = injectSession();
  protected readonly hasAccounts = accounts.length > 0;
  protected readonly canAdminister = computed(() =>
    canAdminister(this.session.data()),
  );
  protected readonly links = computed(() =>
    screens.filter((screen) => canOpen(this.session.data(), screen)),
  );
  protected readonly menu = computed(() => splitMenu(this.links()));
}
