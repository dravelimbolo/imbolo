import { Component, input } from "@angular/core";
import { RouterLink } from "@angular/router";

{{items_display_import}}{{items_language_import}}import { Icone } from "../../../ui";
import { type Item, nameOf } from "./data";
import { pictureOf } from "./fichiers";

/** Images des éléments. */
@Component({
  selector: "app-{{module_kebab}}-{{plural_kebab}}-elements",
  host: { class: "sans-boite" },
  imports: [Icone, RouterLink],
  templateUrl: "./elements.html",
})
export class Elements {
{{angular_items_language}}  protected readonly nameOf = nameOf;
  protected readonly pictureOf = pictureOf;
{{angular_items_displays}}  protected readonly path = "/{{module}}/{{plural}}";
  readonly items = input.required<Item[]>();
}
