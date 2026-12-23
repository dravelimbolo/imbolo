import {
  booleanAttribute,
  Component,
  effect,
  input,
  viewChild,
} from "@angular/core";
import { MatCheckbox } from "@angular/material/checkbox";
import {
  MatError,
  MatFormField,
  MatHint,
  MatLabel,
} from "@angular/material/form-field";
import { MatInput } from "@angular/material/input";

import { t } from "../api/language";

@Component({
  selector: "app-champ",
  imports: [MatError, MatFormField, MatHint, MatInput, MatLabel],
  template: `
    <mat-form-field
      appearance="outline"
      floatLabel="always"
      subscriptSizing="dynamic"
      hideRequiredMarker
    >
      <mat-label
        >{{ libelle()
        }}{{ facultatif() ? " " + t("(facultatif)") : "" }}</mat-label
      >
      <input
        matInput
        [id]="nom()"
        [name]="nom()"
        [type]="type()"
        [autocomplete]="autocomplete()"
        [attr.value]="valeur()"
        [required]="!facultatif()"
      />
      @if (aide()) {
        <mat-hint>{{ aide() }}</mat-hint>
      }
      @if (erreur()) {
        <mat-error>
          @if (aide()) {
            <p>{{ aide() }}</p>
          }
          <p class="message">{{ erreur() }}</p>
        </mat-error>
      }
    </mat-form-field>
  `,
})
export class Champ {
  protected readonly t = t;
  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
  /** Valeur de départ : une saisie commencée n'est jamais remplacée. */
  readonly valeur = input<string | number | null>();
  readonly type = input("text");
  readonly autocomplete = input<AutoFill>("off");
  readonly aide = input<string>();
  /** Message de l'API pour ce champ. */
  readonly erreur = input<string>();
  readonly facultatif = input(false, { transform: booleanAttribute });

  private readonly saisie = viewChild.required(MatInput);

  constructor() {
    // Les erreurs viennent de l'API : Material n'a rien à vérifier lui-même.
    effect(() => {
      const saisie = this.saisie();
      saisie.errorState = Boolean(this.erreur());
      saisie.stateChanges.next();
    });
  }
}

@Component({
  selector: "app-case",
  imports: [MatCheckbox],
  template: `
    <mat-checkbox [name]="nom()" [checked]="valeur() ?? false">
      {{ libelle() }}
    </mat-checkbox>
  `,
})
export class Case {
  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
  /** Valeur de départ. */
  readonly valeur = input<boolean>();
}

/** Oui, non ou aucune réponse. Une case ne distingue pas les deux derniers. */
@Component({
  selector: "app-oui-non",
  imports: [MatFormField, MatInput, MatLabel],
  template: `
    <mat-form-field
      appearance="outline"
      floatLabel="always"
      subscriptSizing="dynamic"
    >
      <mat-label>{{ libelle() }} {{ t("(facultatif)") }}</mat-label>
      <select matNativeControl [id]="nom()" [name]="nom()">
        <option value="">{{ t("Non renseigné") }}</option>
        <option value="true" [attr.selected]="valeur() === true ? '' : null">
          {{ t("Oui") }}
        </option>
        <option value="false" [attr.selected]="valeur() === false ? '' : null">
          {{ t("Non") }}
        </option>
      </select>
    </mat-form-field>
  `,
})
export class OuiNon {
  protected readonly t = t;

  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
  /** Valeur de départ. */
  readonly valeur = input<boolean | null>();
}
