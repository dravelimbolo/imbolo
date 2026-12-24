import { t } from "../api/language";

/** Remplace un écran qui n'a pas pu s'afficher. */
export function Erreur() {
  return (
    <>
      <title>{`${t("Erreur")} | {{name}}`}</title>
      <h1>{t("Cette page n'a pas pu s'afficher")}</h1>
      <p>
        {t(
          "Recharger la page suffit souvent, par exemple après une mise à jour.",
        )}
      </p>
      <div className="actions">
        {/* Un vrai chargement, et non une navigation interne. */}
        <a className="bouton bouton-principal" href={window.location.href}>
          {t("Recharger la page")}
        </a>
      </div>
    </>
  );
}
