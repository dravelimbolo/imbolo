import {
  booleanAttribute,
  Component,
  computed,
  type ElementRef,
  input,
  signal,
  viewChild,
} from "@angular/core";

import { boxesOf, digitsOf, moveToEnd } from "../api/digits";
import { t } from "../api/language";
import { classes } from "./classes";

/** Code du téléphone, dans six cases, ou code de secours. La saisie reste un seul champ. */
@Component({
  selector: "app-code",
  host: { "[class]": "classes.champ" },
  template: `
    <label [class]="classes.libelle" [for]="nom()">
      {{ isBackup() ? t("Code de secours") : t("Code à 6 chiffres") }}
    </label>
    <p [class]="classes.aide" [id]="nom() + '-aide'">
      {{
        isBackup()
          ? t("Un des codes gardés à l'activation. Il ne sert qu'une fois.")
          : t("Il s'affiche dans l'application de votre téléphone.")
      }}
    </p>
    <div class="chiffres" [class.en-cases]="!isBackup()">
      <input
        #field
        [class]="isBackup() ? classes.saisie : ''"
        [id]="nom()"
        [name]="nom()"
        [value]="code()"
        [attr.inputmode]="isBackup() ? 'text' : 'numeric'"
        autocomplete="one-time-code"
        [required]="!facultatif()"
        [attr.aria-invalid]="erreur() ? true : null"
        [attr.aria-describedby]="descriptions()"
        (input)="keep(field)"
        (focus)="toEnd($event)"
        (click)="toEnd($event)"
        (keyup)="toEnd($event)"
      />
      <div class="cases-code" aria-hidden="true">
        @for (box of boxes(); track box.rank) {
          <span [class.active]="box.active">{{ box.digit }}</span>
        }
      </div>
    </div>
    <button class="autre" type="button" (click)="change()">
      {{
        isBackup()
          ? t("Utiliser le code du téléphone")
          : t("Utiliser un code de secours")
      }}
    </button>
    @if (erreur()) {
      <p [class]="classes.erreur" [id]="nom() + '-erreur'">{{ erreur() }}</p>
    }
  `,
})
export class Code {
  protected readonly t = t;
  protected readonly classes = classes;
  readonly nom = input.required<string>();
  /** Message de l'API pour ce champ. */
  readonly erreur = input<string>();
  readonly facultatif = input(false, { transform: booleanAttribute });

  protected readonly isBackup = signal(false);
  protected readonly code = signal("");
  protected readonly boxes = computed(() => boxesOf(this.code()));
  protected readonly descriptions = computed(() =>
    this.erreur()
      ? `${this.nom()}-aide ${this.nom()}-erreur`
      : `${this.nom()}-aide`,
  );
  private readonly field =
    viewChild.required<ElementRef<HTMLInputElement>>("field");

  protected keep(input: HTMLInputElement): void {
    this.code.set(this.isBackup() ? input.value : digitsOf(input.value));
    // Un caractère refusé ne change pas `code` : la saisie est corrigée ici.
    input.value = this.code();
  }

  protected toEnd(event: Event): void {
    if (!this.isBackup()) moveToEnd(event);
  }

  protected change(): void {
    this.isBackup.update((isBackup) => !isBackup);
    this.code.set("");
    const input = this.field().nativeElement;
    input.value = "";
    input.focus();
  }
}
