import { Link } from "react-router";

{{items_display_import}}{{items_language_import}}import { Vignette } from "../../../ui";
import { type Item, nameOf } from "./data";
import { pictureOf } from "./fichiers";

const PATH = "/{{module}}/{{plural}}";

/** Images des éléments. */
export function Elements({ items }: { items: Item[] }) {
  return (
    <ul className="grille" role="list">
      {items.map((item) => (
        <li key={item.id}>
          <Link className="objet" to={`${PATH}/${item.id}/fiche`}>
            {{react_drawing}}
            <span className="objet-nom">{nameOf(item)}</span>
            {{react_card_facts}}
          </Link>
        </li>
      ))}
    </ul>
  );
}
