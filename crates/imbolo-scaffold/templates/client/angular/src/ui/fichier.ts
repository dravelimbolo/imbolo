import { Component, input } from "@angular/core";

import { classes } from "./classes";

/** Choix d'un fichier. */
@Component({
  selector: "app-fichier",
  host: { "[class]": "classes.champ" },
  template: `
    <label [class]="classes.libelle" [for]="nom()">{{ libelle() }}</label>
    <input
      [class]="classes.saisie"
      [id]="nom()"
      [name]="nom()"
      type="file"
      required
    />
  `,
})
export class Fichier {
  protected readonly classes = classes;
  readonly nom = input.required<string>();
  readonly libelle = input.required<string>();
}

/** Image envoyée par une personne. */
@Component({
  selector: "app-apercu",
  template: `<img
    [class]="classes.apercu"
    [src]="adresse()"
    [alt]="libelle()"
  />`,
})
export class Apercu {
  protected readonly classes = classes;
  readonly adresse = input.required<string>();
  readonly libelle = input.required<string>();
}
