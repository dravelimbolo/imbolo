import { useQuery } from "@tanstack/react-query";
import { Link, useSearchParams } from "react-router";

import { t } from "../../../api/language";
{{role_import}}import { Alerte, EtatVide, LienBouton, Tableau } from "../../../ui";
import { Cellules, Entetes } from "./Champs";
import { type Item, PAGE_SIZE } from "./data";
import { pageOf } from "./queries";

const PATH = "/{{module}}/{{plural}}";

export function Liste() {
  const [search] = useSearchParams();
  const page = Math.max(0, Math.trunc(Number(search.get("page"))) || 0);
  const { data, error } = useQuery(pageOf(page));
{{can_write}}  const items = data?.items ?? [];
  const pages = Math.ceil((data?.total ?? 0) / PAGE_SIZE);
  return (
    <>
      <title>{`${t("{{title}}")} | {{project}}`}</title>
      <div className="entete">
        <h1>{t("{{title}}")}</h1>
        {canWrite && items.length > 0 && <Ajout />}
      </div>
      {error && <Alerte genre="erreur">{error.message}</Alerte>}
      {!data && !error && <p role="status">{t("Chargement…")}</p>}
      {data && items.length === 0 && <Vide page={page} canWrite={canWrite} />}
      {items.length > 0 && (
        <Tableau legende={`${t("{{title}}")}, ${t("page {page} sur {pages}", { page: page + 1, pages })}`}>
          <thead>
            <tr>
              <Entetes />
              {canWrite && <th scope="col">{t("Actions")}</th>}
            </tr>
          </thead>
          <tbody>
            {items.map((item) => (
              <Ligne key={item.id} item={item} canWrite={canWrite} />
            ))}
          </tbody>
        </Tableau>
      )}
      <Pagination page={page} pages={pages} />
    </>
  );
}

function Ajout() {
  return <LienBouton to={`${PATH}/ajout`}>{t("Ajouter un élément")}</LienBouton>;
}

function Vide({ page, canWrite }: { page: number; canWrite: boolean }) {
  return (
    <EtatVide
      titre={t("Aucun élément")}
      message={t("Les éléments ajoutés apparaîtront ici.")}
    >
      {page > 0 ? (
        <LienBouton to={PATH} genre="secondaire">
          {t("Revenir au début de la liste")}
        </LienBouton>
      ) : (
        canWrite && <Ajout />
      )}
    </EtatVide>
  );
}

interface LigneProps {
  item: Item;
  canWrite: boolean;
}

function Ligne({ item, canWrite }: LigneProps) {
  return (
    <tr>
      <Cellules item={item} />
      {canWrite && (
        <td>
          <div className="actions">
            <Link
              to={`${PATH}/${item.id}`}
              aria-label={t("Modifier l'élément {id}", { id: item.id })}
            >
              {t("Modifier")}
            </Link>
            <Link
              to={`${PATH}/${item.id}/suppression`}
              aria-label={t("Supprimer l'élément {id}", { id: item.id })}
            >
              {t("Supprimer")}
            </Link>
          </div>
        </td>
      )}
    </tr>
  );
}

function Pagination({ page, pages }: { page: number; pages: number }) {
  if (pages < 2 || page >= pages) return null;
  return (
    <nav className="actions" aria-label={t("Pages de la liste")}>
      {page > 0 && (
        <LienBouton to={`${PATH}?page=${page - 1}`} genre="secondaire">
          {t("Page précédente")}
        </LienBouton>
      )}
      {page + 1 < pages && (
        <LienBouton to={`${PATH}?page=${page + 1}`} genre="secondaire">
          {t("Page suivante")}
        </LienBouton>
      )}
    </nav>
  );
}
