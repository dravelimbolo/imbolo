import { booleanAttribute, Component, computed, input } from "@angular/core";

@Component({
  selector: "label[appLibelle]",
  template: `{{ libelle()
    }}@if (facultatif()) {<span class="champ-option"> (facultatif)</span>}`,
})
export class Libelle {
  readonly libelle = input.required<string>();
  readonly facultatif = input(false, { transform: booleanAttribute });
}

@Component({
  selector: "app-champ",
  imports: [Libelle],
  host: { class: "champ" },
  template: `
    <label
      appLibelle
      [for]="nom()"
      [libelle]="libelle()"
      [facultatif]="facultatif()"
    ></label>
    @if (aide()) {
      <p class="champ-aide" [id]="nom() + '-aide'">{{ aide() }}</p>
    }
    <input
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
      <p class="champ-erreur message" [id]="nom() + '-erreur'">
        {{ erreur() }}
      </p>
    }
  `,
})
export class Champ {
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
  host: { class: "champ case" },
  template: `
    <label>
      <input
        [name]="nom()"
        type="checkbox"
        [attr.checked]="valeur() ? '' : null"
      />
      {{ libelle() }}
    </label>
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
  imports: [Libelle],
  host: { class: "champ" },
  template: `
    <label appLibelle [for]="nom()" [libelle]="libelle()" facultatif></label>
    <select [id]="nom()" [name]="nom()">
      <option value="">Non renseigné</option>
      <option value="true" [attr.selected]="valeur() === true ? '' : null">
        Oui
      </option>
      <option value="false" [attr.selected]="valeur() === false ? '' : null">
        Non
      </option>
    </select>
  `,
})
export class OuiNon {
  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
  /** Valeur de départ. */
  readonly valeur = input<boolean | null>();
}
