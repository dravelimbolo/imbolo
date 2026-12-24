import { Component, computed, inject } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute{{angular_router}}, RouterLink } from "@angular/router";
import { injectQuery } from "@tanstack/angular-query";

import { Criteria{{search_readers}} } from "../../../api/criteria";
import { {{display_functions}} } from "../../../api/display";
{{search_import}}import { t } from "../../../api/language";
{{angular_role_import}}import { Alerte, {{search_components}}EtatVide, LienBouton, Tableau } from "../../../ui";
import { FILTERS, PAGE_SIZE } from "./data";
import { {{list_choices_of}}pageOf } from "./queries";

@Component({
  selector: "app-{{module_kebab}}-{{plural_kebab}}-liste",
  imports: [Alerte, {{search_components}}EtatVide, LienBouton, RouterLink, Tableau],
  templateUrl: "./liste.html",
})
export class Liste {
  protected readonly t = t;

{{angular_inject_router}}  private readonly address = toSignal(inject(ActivatedRoute).queryParamMap, {
    requireSync: true,
  });
  protected readonly criteria = computed(() => {
    const address = this.address();
    return new Criteria((name) => address.get(name), FILTERS);
  });
  protected readonly page = computed(() => this.criteria().page);

  protected readonly path = "/{{module}}/{{plural}}";
{{angular_displays}}  protected readonly list = injectQuery(() => pageOf(this.criteria().at(this.page())));
{{angular_can_write}}  protected readonly items = computed(() => this.list.data()?.items ?? []);
  protected readonly pages = computed(() =>
    Math.ceil((this.list.data()?.total ?? 0) / PAGE_SIZE),
  );
{{angular_list_choices}}{{angular_search}}}
