import { useMutation, useQuery } from "@tanstack/react-query";
import { useNavigate, useSearchParams } from "react-router";

import { choosePassword, registration } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { text } from "../../api/form";
import { t } from "../../api/language";
import type { Notice } from "../../app/screen";
import { Alerte, Bouton, Champ, LienBouton } from "../../ui";

/** Ouverte par le lien d'un message. Le jeton sert à l'envoi, pas à l'ouverture. */
export function MotDePasseChoix() {
  const navigate = useNavigate();
  const [search] = useSearchParams();
  const token = search.get("jeton") ?? "";
  const { data: registered } = useQuery(registration);
  const choose = useMutation({
    mutationFn: (form: FormData) =>
      choosePassword(token, text(form, "password")),
    onSuccess: async () => {
      const notice = t(
        "Le mot de passe est enregistré. Connectez-vous avec lui.",
      );
      const state: Notice = { notice };
      await navigate("/auth/connexion", { state, replace: true });
    },
  });
  const error = fieldsOf(choose.error).password;
  return (
    <div className="porte">
      <title>{`${t("Choisir un mot de passe")} | {{name}}`}</title>
      <h1>{t("Choisir un mot de passe")}</h1>
      <form
        className="formulaire"
        onSubmit={(event) => {
          event.preventDefault();
          choose.mutate(new FormData(event.currentTarget));
        }}
      >
        {choose.error && <Alerte genre="erreur">{choose.error.message}</Alerte>}
        <Champ
          nom="password"
          libelle={t("Mot de passe")}
          type="password"
          aide={t("12 caractères au moins. Une phrase convient bien.")}
          autoComplete="new-password"
          erreur={error}
        />
        <Bouton enCours={choose.isPending}>
          {t("Enregistrer le mot de passe")}
        </Bouton>
      </form>
      {choose.error && !error && (
        <div className="actions">
          {registered?.open && (
            <LienBouton to="/auth/inscription" genre="secondaire">
              {t("Créer un compte")}
            </LienBouton>
          )}
          <LienBouton to="/auth/mot-de-passe/oubli" genre="secondaire">
            {t("Mot de passe oublié")}
          </LienBouton>
        </div>
      )}
    </div>
  );
}
