import { Component, input } from "@angular/core";
import { RouterLink } from "@angular/router";

{{items_display_import}}import { iconNamed } from "../../../api/icons";
{{items_language_import}}import { Icone } from "../../../ui";
import { type Item, nameOf } from "./data";
import screen from "./routes";

/** Peu de valeurs : chaque élément a sa tuile. */
@Component({
  selector: "app-{{module_kebab}}-{{plural_kebab}}-elements",
  host: { class: "sans-boite" },
  imports: [Icone, RouterLink],
  templateUrl: "./elements.html",
})
export class Elements {
{{angular_items_language}}  protected readonly iconNamed = iconNamed;
  protected readonly nameOf = nameOf;
{{angular_items_displays}}  protected readonly icon = screen.icon;
  protected readonly path = "/{{module}}/{{plural}}";
  readonly items = input.required<Item[]>();
}
