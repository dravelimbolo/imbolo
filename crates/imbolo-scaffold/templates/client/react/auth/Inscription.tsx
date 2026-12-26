import { useMutation } from "@tanstack/react-query";
import { Link, useNavigate } from "react-router";

import { register } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { text } from "../../api/form";
import { t } from "../../api/language";
import type { Notice } from "../../app/screen";
import { sendsMessages } from "../../generated/settings";
import { Alerte, Bouton, Champ } from "../../ui";
import { MessageEnvoye } from "./MessageEnvoye";

export function Inscription() {
  const navigate = useNavigate();
  const create = useMutation({
    mutationFn: (form: FormData) => {
      const email = text(form, "email");
      const password = text(form, "password");
      return register(sendsMessages ? { email } : { email, password });
    },
    onSuccess: async () => {
      if (sendsMessages) return;
      const state: Notice = {
        notice: t("Le compte est créé. Connectez-vous."),
      };
      await navigate("/auth/connexion", { state });
    },
  });
  if (create.isSuccess && sendsMessages) return <MessageEnvoye />;
  const errors = fieldsOf(create.error);
  return (
    <div className="porte">
      <title>{`${t("Créer un compte")} | {{name}}`}</title>
      <h1>{t("Créer un compte")}</h1>
      <form
        className="formulaire"
        onSubmit={(event) => {
          event.preventDefault();
          create.mutate(new FormData(event.currentTarget));
        }}
      >
        {create.error && <Alerte genre="erreur">{create.error.message}</Alerte>}
        <Champ
          nom="email"
          libelle={t("Adresse électronique")}
          type="email"
          aide={t("Par exemple nom@exemple.fr")}
          autoComplete="username"
          erreur={errors.email}
        />
        {sendsMessages ? (
          <p>
            {t(
              "Vous choisirez votre mot de passe en ouvrant le lien envoyé à cette adresse.",
            )}
          </p>
        ) : (
          <Champ
            nom="password"
            libelle={t("Mot de passe")}
            type="password"
            aide={t("12 caractères au moins. Une phrase convient bien.")}
            autoComplete="new-password"
            erreur={errors.password}
          />
        )}
        <Bouton enCours={create.isPending}>
          {sendsMessages ? t("Recevoir le lien") : t("Créer mon compte")}
        </Bouton>
      </form>
      <p>
        {t("Déjà inscrit ?")}{" "}
        <Link to="/auth/connexion">{t("Se connecter")}</Link>
      </p>
    </div>
  );
}
