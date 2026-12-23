import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useSearchParams } from "react-router";

import { nextPage, signIn } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { optionalText, text } from "../../api/form";
import { SESSION } from "../../app/session";
import { sendsMessages } from "../../generated/settings";
import { Alerte, Bouton, Champ } from "../../ui";

export function Connexion() {
  const queries = useQueryClient();
  const navigate = useNavigate();
  const [search] = useSearchParams();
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
    },
  });
  const errors = fieldsOf(enter.error);
  return (
    <>
      <title>Se connecter | {{name}}</title>
      <h1>Se connecter</h1>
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
          libelle="Adresse électronique"
          type="email"
          autoComplete="username"
          erreur={errors.email}
        />
        <Champ
          nom="password"
          libelle="Mot de passe"
          type="password"
          autoComplete="current-password"
          erreur={errors.password}
        />
        <details open={errors.code ? true : undefined}>
          <summary>J'utilise la double authentification</summary>
          <Champ
            nom="code"
            libelle="Code"
            aide="Code à 6 chiffres du téléphone, ou code de secours"
            autoComplete="one-time-code"
            erreur={errors.code}
            facultatif
          />
        </details>
        <Bouton enCours={enter.isPending}>Se connecter</Bouton>
      </form>
      {sendsMessages && (
        <p>
          <Link to="/auth/mot-de-passe/oubli">Mot de passe oublié ?</Link>
        </p>
      )}
      <p>
        Pas encore de compte ?{" "}
        <Link to="/auth/inscription">Créer un compte</Link>
      </p>
    </>
  );
}
