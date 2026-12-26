import {
  afterNextRender,
  Component,
  DestroyRef,
  type ElementRef,
  inject,
  input,
  model,
  viewChild,
} from "@angular/core";

import { t } from "../api/language";
import { Icone } from "./icone";

/** Affiche un mot de passe à la demande. Il est masqué de nouveau à l'envoi. */
@Component({
  selector: "app-oeil",
  imports: [Icone],
  host: { class: "sans-boite" },
  template: `
    <button
      #button
      class="oeil"
      type="button"
      [attr.aria-label]="t('Afficher le mot de passe')"
      [attr.aria-controls]="nom()"
      [attr.aria-pressed]="visible()"
      (click)="visible.set(!visible())"
    >
      <svg appIcone nom="eye"></svg>
      <svg appIcone nom="eye-off"></svg>
    </button>
  `,
})
export class Oeil {
  protected readonly t = t;
  /** Nom de la saisie à afficher. */
  readonly nom = input.required<string>();
  readonly visible = model.required<boolean>();

  private readonly button =
    viewChild.required<ElementRef<HTMLButtonElement>>("button");

  constructor() {
    const destroyed = inject(DestroyRef);
    // Le navigateur ne doit pas retenir la saisie comme un texte ordinaire.
    const hide = () => this.visible.set(false);
    afterNextRender(() => {
      const form = this.button().nativeElement.form;
      form?.addEventListener("submit", hide);
      destroyed.onDestroy(() => form?.removeEventListener("submit", hide));
    });
  }
}
