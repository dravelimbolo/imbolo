import { Component, input } from "@angular/core";
import { RouterLink } from "@angular/router";

import type { Criteria } from "../../../api/criteria";
{{items_display_import}}{{items_language_import}}import { Icone, Tableau } from "../../../ui";
import type { Item } from "./data";
import screen from "./routes";

@Component({
  selector: "app-{{module_kebab}}-{{plural_kebab}}-elements",
  host: { class: "sans-boite" },
  imports: [Icone, RouterLink, Tableau],
  templateUrl: "./elements.html",
})
export class Elements {
{{angular_items_language}}{{angular_items_displays}}  protected readonly icon = screen.icon;
  protected readonly path = "/{{module}}/{{plural}}";
  readonly items = input.required<Item[]>();
  readonly criteria = input.required<Criteria>();
  readonly pages = input.required<number>();
  readonly rights = input.required<{ change: boolean; remove: boolean }>();
}
