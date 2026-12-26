import { Component, DestroyRef, inject, input, signal } from "@angular/core";

import { t } from "../api/language";
import { copy, type Outcome, SHOWN } from "../ui/clipboard";

/** Bouton « Copier » et son résultat. */
@Component({
  selector: "app-copie",
  host: { class: "sans-boite" },
  template: `
    <button
      type="button"
      class="copier"
      [class.copie-reussie]="outcome() === 'reussite'"
      [attr.aria-label]="outcome() === 'reussite' ? t('Copié') : name()"
      (click)="run()"
    >
      <span>{{ outcome() === "reussite" ? t("Copié") : t("Copier") }}</span>
    </button>
    <p role="status" [class]="outcome() === 'echec' ? 'aide-copie' : 'discret'">
      @switch (outcome()) {
        @case ("reussite") {
          {{ done() }}
        }
        @case ("echec") {
          {{
            t(
              "Copie automatique indisponible. Utilisez Ctrl+C, ⌘C ou le menu Copier."
            )
          }}
        }
      }
    </p>
  `,
})
export class Copie {
  readonly text = input.required<string>();
  /** Nom lu par un lecteur d'écran. */
  readonly name = input.required<string>();
  /** Confirmation lue par un lecteur d'écran. */
  readonly done = input.required<string>();
  readonly source = input.required<Element>();

  protected readonly t = t;
  protected readonly outcome = signal<Outcome>("repos");
  private timer = 0;

  constructor() {
    inject(DestroyRef).onDestroy(() => window.clearTimeout(this.timer));
  }

  protected async run(): Promise<void> {
    window.clearTimeout(this.timer);
    const isDone = await copy(this.text(), this.source());
    this.outcome.set(isDone ? "reussite" : "echec");
    if (isDone)
      this.timer = window.setTimeout(() => this.outcome.set("repos"), SHOWN);
  }
}
