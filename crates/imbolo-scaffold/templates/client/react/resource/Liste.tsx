import { useQuery } from "@tanstack/react-query";
import { {{react_navigate}}useSearchParams } from "react-router";

import { Criteria, withParameters } from "../../../api/criteria";
import { t } from "../../../api/language";
{{role_import}}import { Alerte, {{react_button}}EtatVide, Icone, LienBouton, Pagination{{react_search_component}} } from "../../../ui";
{{react_filters_import}}import { FILTERS, PAGE_SIZE } from "./data";
import { Elements } from "./Elements";
import { pageOf } from "./queries";
import screen from "./routes";

const PATH = "/{{module}}/{{plural}}";

export function Liste() {
  const [address] = useSearchParams();
  const criteria = new Criteria((name) => address.get(name), FILTERS);
  const { page } = criteria;
  const { data, error } = useQuery(pageOf(criteria.at(page)));
{{rights}}  const items = data?.items ?? [];
  const total = data?.total ?? 0;
  const pages = Math.ceil(total / PAGE_SIZE);
  return (
    <>
      <title>{`${t("{{title}}")} | {{project}}`}</title>
      <div className="entete">
        <div className="entete-titre">
          <span className="dessin">
            <Icone nom={screen.icon} />
          </span>
          <h1>{t("{{title}}")}</h1>
        </div>
        {rights.add && items.length > 0 && <Ajout />}
      </div>
{{react_form}}      {error && <Alerte genre="erreur">{error.message}</Alerte>}
      {!data && !error && <p role="status">{t("Chargement…")}</p>}
      {data && items.length === 0 && <Vide criteria={criteria} pages={pages} canAdd={rights.add} />}
      {items.length > 0 && (
        <>
          <Elements {{react_elements}} />
          <Pagination
            chemin={PATH}
            criteres={criteria}
            total={total}
            taille={PAGE_SIZE}
          />
        </>
      )}
    </>
  );
}

{{react_search}}
function Ajout() {
  return (
    <LienBouton to={`${PATH}/ajout`}>
      <Icone nom="plus" />
      {t("Ajouter un élément")}
    </LienBouton>
  );
}

interface VideProps {
  criteria: Criteria;
  pages: number;
  canAdd: boolean;
}

function Vide({ criteria, pages, canAdd }: VideProps) {
  if (pages === 0 && criteria.isFiltered) {
    return (
      <EtatVide
        titre={t("Aucun résultat")}
        message={t("Aucun élément ne correspond à cette recherche.")}
      >
        <LienBouton to={PATH} genre="secondaire">
          {t("Effacer la recherche")}
        </LienBouton>
      </EtatVide>
    );
  }
  return (
    <EtatVide
      titre={t("Aucun élément")}
      message={t("Les éléments ajoutés apparaîtront ici.")}
    >
      {criteria.page > 0 ? (
        <LienBouton to={withParameters(PATH, criteria.at(0))} genre="secondaire">
          {t("Revenir au début de la liste")}
        </LienBouton>
      ) : (
        canAdd && <Ajout />
      )}
    </EtatVide>
  );
}
