import { Link } from "react-router";

{{react_items_criteria_import}}{{items_display_import}}{{items_language_import}}import { Icone, Tableau } from "../../../ui";
import type { Item } from "./data";
import screen from "./routes";

const PATH = "/{{module}}/{{plural}}";

interface Rights {
  change: boolean;
  remove: boolean;
}

interface Props {
  items: Item[];
  criteria: Criteria;
  pages: number;
  rights: Rights;
}

export function Elements({ items, criteria, pages, rights }: Props) {
  const legend = t("page {page} sur {pages}", { page: criteria.page + 1, pages });
  const hasActions = rights.change || rights.remove;
  return (
    <Tableau legende={`${t("{{title}}")}, ${legend}`}>
      <thead>
        <tr>
{{react_headers}}          {hasActions && (
            <th className="gestes" scope="col">
              {t("Actions")}
            </th>
          )}
        </tr>
      </thead>
      <tbody>
        {items.map((item) => (
          <tr key={item.id}>
{{react_cells}}            {hasActions && <Gestes id={item.id} rights={rights} />}
          </tr>
        ))}
      </tbody>
    </Tableau>
  );
}

function Gestes({ id, rights }: { id: number; rights: Rights }) {
  return (
    <td className="gestes">
      <div className="actions">
        {rights.change && (
          <Link
            className="geste"
            to={`${PATH}/${id}`}
            aria-label={t("Modifier l'élément {id}", { id })}
          >
            <Icone nom="pencil" />
            {t("Modifier")}
          </Link>
        )}
        {rights.remove && (
          <Link
            className="geste geste-danger"
            to={`${PATH}/${id}/suppression`}
            aria-label={t("Supprimer l'élément {id}", { id })}
            title={t("Supprimer")}
          >
            <Icone nom="trash-2" />
          </Link>
        )}
      </div>
    </td>
  );
}
