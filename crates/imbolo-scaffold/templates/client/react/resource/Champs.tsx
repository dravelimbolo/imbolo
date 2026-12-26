// Tout ce qui change quand la ressource gagne un champ, avec data.ts.
{{react_query_import}}{{react_link_import}}{{react_criteria_import}}import { {{react_display}}{{display_functions}} } from "../../../api/display";
import { t } from "../../../api/language";
import { {{fields_import}} } from "../../../ui";
import type { Item } from "./data";
{{react_choices_import}}
interface SaisiesProps {
  /** Vide pour un ajout. */
  item: Partial<Item>;
{{errors_prop}}}

export function Saisies({{errors_parameter}}: SaisiesProps) {
{{react_choices}}  return (
    <>
{{inputs}}    </>
  );
}

{{react_filters}}
{{react_content}}/** Toutes les valeurs, avant une suppression. */
export function Details({ item }: { item: Item }) {
  return (
    <dl className="valeurs">
{{details}}    </dl>
  );
}
