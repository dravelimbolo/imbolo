import { Component, computed, input } from "@angular/core";
import { RouterLink } from "@angular/router";

import { type Criteria, pagesAround } from "../api/criteria";
import { t } from "../api/language";
import { LienBouton } from "./bouton";
import { Icone } from "./icone";

/** Éléments montrés parmi tous ceux trouvés, avec les autres pages. */
@Component({
  selector: "app-pagination",
  host: { class: "sans-boite" },
  imports: [Icone, LienBouton, RouterLink],
  template: `
    <nav class="pages" [attr.aria-label]="t('Pages de la liste')">
      <p>{{ range() }}</p>
      @if (page() > 0) {
        <a
          appLienBouton
          genre="secondaire"
          rel="prev"
          [routerLink]="chemin()"
          [queryParams]="criteres().at(page() - 1)"
          ><svg appIcone nom="arrow-left"></svg>{{ t("Page précédente") }}</a
        >
      }
      @if (count() > 1) {
        <ul role="list">
          @for (number of numbers(); track $index) {
            @if (number === null) {
              <li aria-hidden="true">…</li>
            } @else {
              <li>
                <a
                  [routerLink]="chemin()"
                  [queryParams]="criteres().at(number)"
                  [attr.aria-current]="number === page() ? 'page' : null"
                  [attr.aria-label]="t('Page {numero}', { numero: number + 1 })"
                  >{{ number + 1 }}</a
                >
              </li>
            }
          }
        </ul>
      }
      @if (page() + 1 < count()) {
        <a
          appLienBouton
          genre="secondaire"
          rel="next"
          [routerLink]="chemin()"
          [queryParams]="criteres().at(page() + 1)"
          >{{ t("Page suivante") }}<svg appIcone nom="arrow-right"></svg
        ></a>
      }
    </nav>
  `,
})
export class Pagination {
  protected readonly t = t;
  readonly chemin = input.required<string>();
  readonly criteres = input.required<Criteria>();
  readonly total = input.required<number>();
  /** Éléments par page. */
  readonly taille = input.required<number>();
  protected readonly page = computed(() => this.criteres().page);
  protected readonly count = computed(() =>
    Math.ceil(this.total() / this.taille()),
  );
  protected readonly numbers = computed(() =>
    pagesAround(this.page(), this.count()),
  );
  protected readonly range = computed(() => {
    const start = this.page() * this.taille();
    const total = this.total();
    const fin = Math.min(start + this.taille(), total);
    return t("{debut} à {fin} sur {total}", { debut: start + 1, fin, total });
  });
}
