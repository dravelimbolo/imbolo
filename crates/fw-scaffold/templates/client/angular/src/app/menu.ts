import { Component, computed } from "@angular/core";
import { RouterLink, RouterLinkActive } from "@angular/router";

import { t } from "../api/language";
import { accounts, screens } from "../generated/screens";
import { Deconnexion } from "./deconnexion";
import { injectSession } from "./session";

@Component({
  selector: "app-menu",
  host: { class: "sans-boite" },
  imports: [Deconnexion, RouterLink, RouterLinkActive],
  templateUrl: "./menu.html",
})
export class Menu {
  protected readonly t = t;

  protected readonly session = injectSession();
  protected readonly hasAccounts = accounts.length > 0;
  protected readonly links = computed(() =>
    screens.filter((screen) => screen.isPublic || this.session.data()),
  );
}
