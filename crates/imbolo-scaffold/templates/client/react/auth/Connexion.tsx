import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useSearchParams } from "react-router";

import { nextPage, registration, signIn } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { optionalText, text } from "../../api/form";
import { refreshLanguage, t } from "../../api/language";
import { SESSION } from "../../app/session";
import { sendsMessages } from "../../generated/settings";
import { Alerte, Bouton, Champ } from "../../ui";

export function Connexion() {
  const queries = useQueryClient();
  const navigate = useNavigate();
  const [search] = useSearchParams();
  const { data: registered } = useQuery(registration);
  const enter = useMutation({
    mutationFn: (form: FormData) =>
      signIn({
        email: text(form, "email"),
        password: text(form, "password"),
        code: optionalText(form, "code"),
      }),
    onSuccess: async (session) => {
      // Une session expirée a pu laisser les données d'une autre personne.
      queries.removeQueries({
        predicate: ({ queryKey }) => queryKey[0] !== SESSION[0],
      });
      queries.setQueryData(SESSION, session);
      await navigate(nextPage(search), { replace: true });
      refreshLanguage();
    },
  });
  const errors = fieldsOf(enter.error);
  return (
    <>
      <title>{`${t("Se connecter")} | {{name}}`}</title>
      <h1>{t("Se connecter")}</h1>
      <form
        className="formulaire"
        onSubmit={(event) => {
          event.preventDefault();
          enter.mutate(new FormData(event.currentTarget));
        }}
      >
        {enter.error && <Alerte genre="erreur">{enter.error.message}</Alerte>}
        <Champ
          nom="email"
          libelle={t("Adresse électronique")}
          type="email"
          autoComplete="username"
          erreur={errors.email}
        />
        <Champ
          nom="password"
          libelle={t("Mot de passe")}
          type="password"
          autoComplete="current-password"
          erreur={errors.password}
        />
        <details open={errors.code ? true : undefined}>
          <summary>{t("J'utilise la double authentification")}</summary>
          <Champ
            nom="code"
            libelle={t("Code")}
            aide={t("Code à 6 chiffres du téléphone, ou code de secours")}
            autoComplete="one-time-code"
            erreur={errors.code}
            facultatif
          />
        </details>
        <Bouton enCours={enter.isPending}>{t("Se connecter")}</Bouton>
      </form>
      {sendsMessages && (
        <p>
          <Link to="/auth/mot-de-passe/oubli">
            {t("Mot de passe oublié ?")}
          </Link>
        </p>
      )}
      {registered?.open && (
        <p>
          {t("Pas encore de compte ?")}{" "}
          <Link to="/auth/inscription">{t("Créer un compte")}</Link>
        </p>
      )}
    </>
  );
}
