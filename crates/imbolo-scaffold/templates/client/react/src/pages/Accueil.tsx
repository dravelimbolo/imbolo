import { t } from "../api/language";

export function Accueil() {
  return (
    <>
      <title>{`${t("Accueil")} | {{name}}`}</title>
      <h1>{t("Bienvenue")}</h1>
      <p>
        {t("Cette page se modifie dans {fichier}.", {
          fichier: "client/src/pages/Accueil.tsx",
        })}
      </p>
    </>
  );
}
