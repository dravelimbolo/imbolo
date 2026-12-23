import { t } from "../api/language";
import { LienBouton } from "../ui";

export function Introuvable() {
  return (
    <>
      <title>{`${t("Page introuvable")} | {{name}}`}</title>
      <h1>{t("Page introuvable")}</h1>
      <p>{t("Cette adresse ne correspond à aucune page.")}</p>
      <div className="actions">
        <LienBouton to="/">{t("Revenir à l'accueil")}</LienBouton>
      </div>
    </>
  );
}
