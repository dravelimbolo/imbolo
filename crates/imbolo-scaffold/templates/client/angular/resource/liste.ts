import { Component, computed, inject } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute{{angular_router}}, RouterLink } from "@angular/router";
import { injectQuery } from "@tanstack/angular-query";

import { Criteria{{search_readers}} } from "../../../api/criteria";
{{search_import}}import { t } from "../../../api/language";
{{angular_role_import}}import { Alerte, {{search_components}}EtatVide, Icone, LienBouton, Pagination } from "../../../ui";
import { FILTERS, PAGE_SIZE } from "./data";
import { Elements } from "./elements";
import { {{list_choices_of}}pageOf } from "./queries";
import screen from "./routes";

@Component({
  selector: "app-{{module_kebab}}-{{plural_kebab}}-liste",
  imports: [Alerte, {{search_components}}Elements, EtatVide, Icone, LienBouton, Pagination, RouterLink],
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

  protected readonly icon = screen.icon;
  protected readonly size = PAGE_SIZE;
  protected readonly path = "/{{module}}/{{plural}}";
  protected readonly list = injectQuery(() => pageOf(this.criteria().at(this.page())));
{{angular_rights}}  protected readonly items = computed(() => this.list.data()?.items ?? []);
  protected readonly total = computed(() => this.list.data()?.total ?? 0);
  protected readonly pages = computed(() => Math.ceil(this.total() / PAGE_SIZE));
{{angular_list_choices}}{{angular_search}}}
