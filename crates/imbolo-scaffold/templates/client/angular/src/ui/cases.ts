import { Component, computed, input } from "@angular/core";

import { type Choice, withLinked } from "../api/choices";
import { t } from "../api/language";
import { classes } from "./classes";

/** Plusieurs éléments à cocher. Ceux déjà enregistrés sont toujours proposés. */
@Component({
  selector: "app-cases",
  template: `
    <fieldset
      [class]="classes.champ"
      [attr.aria-describedby]="erreur() ? nom() + '-erreur' : null"
    >
      <legend [class]="classes.libelle">
        {{ libelle() }}
        <span [class]="classes.option">{{ t("(facultatif)") }}</span>
      </legend>
      @if (choix() && proposed().length === 0) {
        <p [class]="classes.aide">{{ t("Aucun choix pour le moment") }}</p>
      }
      @for (element of proposed(); track element.id) {
        <div [class]="classes.case.cadre">
          <label [class]="classes.case.libelle">
            <input
              [class]="classes.case.saisie"
              [name]="nom()"
              type="checkbox"
              [value]="element.id"
              [attr.checked]="valeurs()?.includes(element.id) ? '' : null"
            />
            {{ element.label }}
          </label>
        </div>
      }
      @if (erreur()) {
        <p [class]="classes.erreur" [id]="nom() + '-erreur'">
          {{ erreur() }}
        </p>
      }
    </fieldset>
  `,
})
export class Cases {
  protected readonly t = t;
  protected readonly classes = classes;
  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
  /** Identifiants enregistrés, et leurs noms dans le même ordre. */
  readonly valeurs = input<readonly number[]>();
  readonly textes = input<readonly string[]>();
  /** Absents pendant le chargement. */
  readonly choix = input<readonly Choice[]>();
  readonly erreur = input<string>();

  protected readonly proposed = computed(() =>
    withLinked(this.choix(), this.valeurs(), this.textes()),
  );
}
