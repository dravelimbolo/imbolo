import { Link } from "react-router";

import { type Criteria, pagesAround, withParameters } from "../api/criteria";
import { t } from "../api/language";
import { LienBouton } from "./Bouton";
import { Icone } from "./Icone";

interface Props {
  chemin: string;
  criteres: Criteria;
  total: number;
  /** Éléments par page. */
  taille: number;
}

/** Éléments montrés parmi tous ceux trouvés, avec les autres pages. */
export function Pagination({ chemin, criteres, total, taille }: Props) {
  const { page } = criteres;
  const count = Math.ceil(total / taille);
  const start = page * taille;
  const to = (page: number) => withParameters(chemin, criteres.at(page));
  return (
    <nav className="pages" aria-label={t("Pages de la liste")}>
      <p>
        {t("{debut} à {fin} sur {total}", {
          debut: start + 1,
          fin: Math.min(start + taille, total),
          total,
        })}
      </p>
      {page > 0 && (
        <LienBouton to={to(page - 1)} genre="secondaire" rel="prev">
          <Icone nom="arrow-left" />
          {t("Page précédente")}
        </LienBouton>
      )}
      {count > 1 && (
        <ul role="list">
          {pagesAround(page, count).map((number, index) => (
            <Numero
              key={number ?? `saut-${index}`}
              page={page}
              number={number}
              to={to}
            />
          ))}
        </ul>
      )}
      {page + 1 < count && (
        <LienBouton to={to(page + 1)} genre="secondaire" rel="next">
          {t("Page suivante")}
          <Icone nom="arrow-right" />
        </LienBouton>
      )}
    </nav>
  );
}

interface NumeroProps {
  page: number;
  number: number | null;
  to: (page: number) => string;
}

function Numero({ page, number, to }: NumeroProps) {
  if (number === null) return <li aria-hidden="true">…</li>;
  return (
    <li>
      <Link
        to={to(number)}
        aria-current={number === page ? "page" : undefined}
        aria-label={t("Page {numero}", { numero: number + 1 })}
      >
        {number + 1}
      </Link>
    </li>
  );
}
