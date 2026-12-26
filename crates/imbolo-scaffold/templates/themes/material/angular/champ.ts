import {
  booleanAttribute,
  Component,
  computed,
  effect,
  input,
  signal,
  viewChild,
} from "@angular/core";
import { MatCheckbox } from "@angular/material/checkbox";
import {
  MatError,
  MatFormField,
  MatHint,
  MatLabel,
  MatSuffix,
} from "@angular/material/form-field";
import { MatInput } from "@angular/material/input";

import { type Choice, withCurrent } from "../api/choices";
import { shownChoice } from "../api/display";
import { t } from "../api/language";
import { Oeil } from "./oeil";

@Component({
  selector: "app-champ",
  imports: [
    MatError,
    MatFormField,
    MatHint,
    MatInput,
    MatLabel,
    MatSuffix,
    Oeil,
  ],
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
        [type]="visible() ? 'text' : type()"
        [attr.step]="step()"
        [autocomplete]="autocomplete()"
        [attr.value]="valeur()"
        [required]="!facultatif() && !filtre()"
      />
      @if (type() === "password") {
        <app-oeil matSuffix [nom]="nom()" [(visible)]="visible" />
      }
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
  protected readonly visible = signal(false);
  protected readonly t = t;
  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
  /** Valeur de départ : une saisie commencée n'est jamais remplacée. */
  readonly valeur = input<string | number | null>();
  readonly type = input("text");
  /** Écart entre deux valeurs, comme 0.01 pour un prix. */
  readonly step = input<string>();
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

/** Texte de plusieurs lignes. */
@Component({
  selector: "app-zone",
  imports: [MatFormField, MatHint, MatInput, MatLabel],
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
      <textarea
        matInput
        [id]="nom()"
        [name]="nom()"
        rows="6"
        [required]="!facultatif()"
        [attr.aria-invalid]="erreur() ? true : null"
        [attr.aria-describedby]="erreur() ? nom() + '-erreur' : null"
        >{{ valeur() }}</textarea>
      @if (aide()) {
        <mat-hint>{{ aide() }}</mat-hint>
      }
    </mat-form-field>
    @if (erreur()) {
      <p class="message" [id]="nom() + '-erreur'">{{ erreur() }}</p>
    }
  `,
})
export class Zone {
  protected readonly t = t;
  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
  /** Valeur de départ : une saisie commencée n'est jamais remplacée. */
  readonly valeur = input<string | null>();
  readonly aide = input<string>();
  /** Message de l'API pour ce champ. */
  readonly erreur = input<string>();
  readonly facultatif = input(false, { transform: booleanAttribute });
}

/** Une valeur parmi des valeurs fixes. */
@Component({
  selector: "app-liste-deroulante",
  imports: [MatFormField, MatHint, MatInput, MatLabel],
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
        @for (element of valeurs(); track element) {
          <option
            [value]="element"
            [attr.selected]="element === valeur() ? '' : null"
          >
            {{ shownChoice(element) }}
          </option>
        }
      </select>
      @if (aide()) {
        <mat-hint>{{ aide() }}</mat-hint>
      }
    </mat-form-field>
    @if (erreur()) {
      <p class="message" [id]="nom() + '-erreur'">{{ erreur() }}</p>
    }
  `,
})
export class ListeDeroulante {
  protected readonly t = t;
  protected readonly shownChoice = shownChoice;
  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
  /** Valeurs fixes : `en_attente` s'affiche « En attente ». */
  readonly valeurs = input.required<readonly string[]>();
  /** Valeur de départ : une saisie commencée n'est jamais remplacée. */
  readonly valeur = input<string | null>();
  readonly aide = input<string>();
  /** Message de l'API pour ce champ. */
  readonly erreur = input<string>();
  readonly facultatif = input(false, { transform: booleanAttribute });
  /** Saisie d'une recherche : jamais obligatoire. */
  readonly filtre = input(false, { transform: booleanAttribute });
}
