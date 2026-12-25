import { useQuery } from "@tanstack/react-query";
import { Link, {{react_navigate}}useSearchParams } from "react-router";

import { Criteria, withParameters } from "../../../api/criteria";
import { t } from "../../../api/language";
{{role_import}}import { Alerte, {{react_button}}EtatVide, LienBouton, Tableau } from "../../../ui";
import { Cellules, Entetes{{react_fields}} } from "./Champs";
import { FILTERS, type Item, PAGE_SIZE } from "./data";
import { pageOf } from "./queries";

const PATH = "/{{module}}/{{plural}}";

export function Liste() {
  const [address] = useSearchParams();
  const criteria = new Criteria((name) => address.get(name), FILTERS);
  const { page } = criteria;
  const { data, error } = useQuery(pageOf(criteria.at(page)));
{{rights}}  const items = data?.items ?? [];
  const pages = Math.ceil((data?.total ?? 0) / PAGE_SIZE);
  return (
    <>
      <title>{`${t("{{title}}")} | {{project}}`}</title>
      <div className="entete">
        <h1>{t("{{title}}")}</h1>
        {rights.add && items.length > 0 && <Ajout />}
      </div>
{{react_form}}      {error && <Alerte genre="erreur">{error.message}</Alerte>}
      {!data && !error && <p role="status">{t("Chargement…")}</p>}
      {data && items.length === 0 && <Vide criteria={criteria} pages={pages} canAdd={rights.add} />}
      {items.length > 0 && (
        <Tableau legende={`${t("{{title}}")}, ${t("page {page} sur {pages}", { page: page + 1, pages })}`}>
          <thead>
            <tr>
              <Entetes{{react_headers_attribute}} />
              <EnteteActions rights={rights} />
            </tr>
          </thead>
          <tbody>
            {items.map((item) => (
              <Ligne key={item.id} item={item} rights={rights} />
            ))}
          </tbody>
        </Tableau>
      )}
      <Pagination criteria={criteria} pages={pages} />
    </>
  );
}

{{react_search}}
function Ajout() {
  return <LienBouton to={`${PATH}/ajout`}>{t("Ajouter un élément")}</LienBouton>;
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

interface ActionsProps {
  rights: { change: boolean; remove: boolean };
}

function EnteteActions({ rights }: ActionsProps) {
  if (!rights.change && !rights.remove) return null;
  return <th scope="col">{t("Actions")}</th>;
}

interface LigneProps extends ActionsProps {
  item: Item;
}

function Ligne({ item, rights }: LigneProps) {
  return (
    <tr>
      <Cellules item={item} />
      {(rights.change || rights.remove) && (
        <td>
          <div className="actions">
            {rights.change && (
              <Link
                to={`${PATH}/${item.id}`}
                aria-label={t("Modifier l'élément {id}", { id: item.id })}
              >
                {t("Modifier")}
              </Link>
            )}
            {rights.remove && (
              <Link
                to={`${PATH}/${item.id}/suppression`}
                aria-label={t("Supprimer l'élément {id}", { id: item.id })}
              >
                {t("Supprimer")}
              </Link>
            )}
          </div>
        </td>
      )}
    </tr>
  );
}

interface PaginationProps {
  criteria: Criteria;
  pages: number;
}

function Pagination({ criteria, pages }: PaginationProps) {
  const { page } = criteria;
  if (pages < 2 || page >= pages) return null;
  return (
    <nav className="actions" aria-label={t("Pages de la liste")}>
      {page > 0 && (
        <LienBouton to={withParameters(PATH, criteria.at(page - 1))} genre="secondaire">
          {t("Page précédente")}
        </LienBouton>
      )}
      {page + 1 < pages && (
        <LienBouton to={withParameters(PATH, criteria.at(page + 1))} genre="secondaire">
          {t("Page suivante")}
        </LienBouton>
      )}
    </nav>
  );
}
