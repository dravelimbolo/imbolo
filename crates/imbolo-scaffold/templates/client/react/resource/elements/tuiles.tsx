import { Link } from "react-router";

{{items_display_import}}import { iconNamed } from "../../../api/icons";
{{items_language_import}}import { Icone } from "../../../ui";
import { type Item, nameOf } from "./data";
import screen from "./routes";

const PATH = "/{{module}}/{{plural}}";

/** Peu de valeurs : chaque élément a sa tuile. */
export function Elements({ items }: { items: Item[] }) {
  return (
    <ul className="tuiles" role="list">
      {items.map((item) => (
        <li key={item.id}>
          <Link className="tuile" to={`${PATH}/${item.id}/fiche`}>
            {{react_drawing}}
            <span className="tuile-texte">
              <span className="objet-nom">{nameOf(item)}</span>
              {{react_tile_fact}}
            </span>
          </Link>
        </li>
      ))}
    </ul>
  );
}
