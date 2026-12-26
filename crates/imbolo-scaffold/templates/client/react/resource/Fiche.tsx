import { useQuery } from "@tanstack/react-query";
import { Link, useParams } from "react-router";

import { t } from "../../../api/language";
{{role_import}}import { Alerte, Icone, LienBouton{{sheet_component}} } from "../../../ui";
{{react_content_import}}import { nameOf } from "./data";
import { itemOf } from "./queries";
{{sheet_imports}}
const PATH = "/{{module}}/{{plural}}";

export function Fiche() {
  const { id = "" } = useParams();
  const { data: item, error } = useQuery(itemOf(id));
{{rights}}  return (
    <>
      <title>{`${item ? nameOf(item) : t("{{label}}")} | {{project}}`}</title>
      <p className="retour">
        <Link to={PATH}>
          <Icone nom="arrow-left" />
          {t("{{title}}")}
        </Link>
      </p>
      {error && <Alerte genre="erreur">{error.message}</Alerte>}
      {!item && !error && <p role="status">{t("Chargement…")}</p>}
      {item && (
        <article className="{{sheet_class}}">
          {{react_drawing}}
          <div className="fiche-texte">
            <h1>{nameOf(item)}</h1>
{{react_content_element}}            {(rights.change || rights.remove) && (
              <div className="actions">
                {rights.change && (
                  <LienBouton to={`${PATH}/${id}`}>
                    <Icone nom="pencil" />
                    {t("Modifier")}
                  </LienBouton>
                )}
                {rights.remove && (
                  <LienBouton to={`${PATH}/${id}/suppression`} genre="secondaire">
                    <Icone nom="trash-2" />
                    {t("Supprimer")}
                  </LienBouton>
                )}
              </div>
            )}
          </div>
        </article>
      )}
    </>
  );
}
