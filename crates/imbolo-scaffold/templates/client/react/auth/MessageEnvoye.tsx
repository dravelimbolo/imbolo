import { t } from "../../api/language";
import { LienBouton } from "../../ui";

/** Même réponse que le compte existe ou non : rien n'est révélé. */
export function MessageEnvoye() {
  return (
    <div className="porte">
      <title>{`${t("Message envoyé")} | {{name}}`}</title>
      <h1>{t("Consultez vos messages")}</h1>
      <p role="status">
        {t(
          "Si cette adresse peut être utilisée, un lien valable une heure vient d'être envoyé.",
        )}
      </p>
      <p>{t("Rien reçu ? Regardez dans les courriers indésirables.")}</p>
      <div className="actions">
        <LienBouton to="/auth/connexion" genre="secondaire">
          {t("Revenir à la connexion")}
        </LienBouton>
      </div>
    </div>
  );
}
