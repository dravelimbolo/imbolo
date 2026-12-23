import { booleanAttribute, Component, computed, input } from "@angular/core";

import { t } from "../api/language";
import { classes } from "./classes";

@Component({
  selector: "label[appLibelle]",
  host: { "[class]": "classes.libelle" },
  template: `{{ libelle() }}
    @if (facultatif()) {
      <span [class]="classes.option"> {{ t("(facultatif)") }}</span>
    }`,
})
export class Libelle {
  protected readonly t = t;

  protected readonly classes = classes;
  readonly libelle = input.required<string>();
  readonly facultatif = input(false, { transform: booleanAttribute });
}

@Component({
  selector: "app-champ",
  imports: [Libelle],
  host: { "[class]": "classes.champ" },
  template: `
    <label
      appLibelle
      [for]="nom()"
      [libelle]="libelle()"
      [facultatif]="facultatif()"
    ></label>
    @if (aide()) {
      <p [class]="classes.aide" [id]="nom() + '-aide'">{{ aide() }}</p>
    }
    <input
      [class]="classes.saisie"
      [id]="nom()"
      [name]="nom()"
      [type]="type()"
      [autocomplete]="autocomplete()"
      [attr.value]="valeur()"
      [required]="!facultatif()"
      [attr.aria-invalid]="erreur() ? true : null"
      [attr.aria-describedby]="descriptions()"
    />
    @if (erreur()) {
      <p [class]="classes.erreur" [id]="nom() + '-erreur'">
        {{ erreur() }}
      </p>
    }
  `,
})
export class Champ {
  protected readonly classes = classes;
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

  protected readonly descriptions = computed(() => {
    const names = [
      this.aide() && `${this.nom()}-aide`,
      this.erreur() && `${this.nom()}-erreur`,
    ];
    return names.filter(Boolean).join(" ") || null;
  });
}

@Component({
  selector: "app-case",
  host: { "[class]": "classes.case.cadre" },
  template: `
    <label [class]="classes.case.libelle">
      <input
        [class]="classes.case.saisie"
        [name]="nom()"
        type="checkbox"
        [attr.checked]="valeur() ? '' : null"
      />
      {{ libelle() }}
    </label>
  `,
})
export class Case {
  protected readonly classes = classes;
  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
  /** Valeur de départ. */
  readonly valeur = input<boolean>();
}

/** Oui, non ou aucune réponse. Une case ne distingue pas les deux derniers. */
@Component({
  selector: "app-oui-non",
  imports: [Libelle],
  host: { "[class]": "classes.champ" },
  template: `
    <label appLibelle [for]="nom()" [libelle]="libelle()" facultatif></label>
    <select [class]="classes.choix" [id]="nom()" [name]="nom()">
      <option value="">{{ t("Non renseigné") }}</option>
      <option value="true" [attr.selected]="valeur() === true ? '' : null">
        {{ t("Oui") }}
      </option>
      <option value="false" [attr.selected]="valeur() === false ? '' : null">
        {{ t("Non") }}
      </option>
    </select>
  `,
})
export class OuiNon {
  protected readonly t = t;

  protected readonly classes = classes;
  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
  /** Valeur de départ. */
  readonly valeur = input<boolean | null>();
}
