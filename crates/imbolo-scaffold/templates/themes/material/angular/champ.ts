import {
  booleanAttribute,
  Component,
  computed,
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

import { type Choice, withCurrent } from "../api/choices";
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
        }}{{
          facultatif() && !filtre() ? " " + t("(facultatif)") : ""
        }}</mat-label
      >
      <input
        matInput
        [id]="nom()"
        [name]="nom()"
        [type]="type()"
        [autocomplete]="autocomplete()"
        [attr.value]="valeur()"
        [required]="!facultatif() && !filtre()"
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
  /** Saisie d'une recherche : jamais obligatoire. */
  readonly filtre = input(false, { transform: booleanAttribute });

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
      <mat-label
        >{{ libelle() }}{{ filtre() ? "" : " " + t("(facultatif)") }}</mat-label
      >
      <select matNativeControl [id]="nom()" [name]="nom()">
        <option value="">
          {{ filtre() ? t("Tous") : t("Non renseigné") }}
        </option>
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
  /** Saisie d'une recherche : jamais obligatoire. */
  readonly filtre = input(false, { transform: booleanAttribute });
}

/** Un élément parmi d'autres. Celui déjà enregistré est toujours proposé. */
@Component({
  selector: "app-choix",
  imports: [MatFormField, MatInput, MatLabel],
  template: `
    <mat-form-field
      appearance="outline"
      floatLabel="always"
      subscriptSizing="dynamic"
      hideRequiredMarker
    >
      <mat-label
        >{{ libelle()
        }}{{
          facultatif() && !filtre() ? " " + t("(facultatif)") : ""
        }}</mat-label
      >
      <select
        matNativeControl
        [id]="nom()"
        [name]="nom()"
        [required]="!facultatif() && !filtre()"
        [attr.aria-invalid]="erreur() ? true : null"
        [attr.aria-describedby]="erreur() ? nom() + '-erreur' : null"
      >
        <option value="">
          {{
            filtre()
              ? t("Tous")
              : facultatif()
                ? t("Non renseigné")
                : t("Choisir")
          }}
        </option>
        @for (element of proposed(); track element.id) {
          <option
            [value]="element.id"
            [attr.selected]="element.id === valeur() ? '' : null"
          >
            {{ element.label }}
          </option>
        }
      </select>
    </mat-form-field>
    @if (erreur()) {
      <p class="message" [id]="nom() + '-erreur'">{{ erreur() }}</p>
    }
  `,
})
export class Choix {
  protected readonly t = t;
  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
  /** Identifiant enregistré, et son nom. */
  readonly valeur = input<number | null>();
  readonly texte = input<string | null>();
  /** Absents pendant le chargement. */
  readonly choix = input<readonly Choice[]>();
  readonly erreur = input<string>();
  readonly facultatif = input(false, { transform: booleanAttribute });
  /** Saisie d'une recherche : jamais obligatoire. */
  readonly filtre = input(false, { transform: booleanAttribute });

  protected readonly proposed = computed(() =>
    withCurrent(this.choix(), this.valeur(), this.texte()),
  );
}
