import { useMutation } from "@tanstack/react-query";
import { Link, useNavigate } from "react-router";

import { register } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { text } from "../../api/form";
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
      const state: Notice = { notice: "Le compte est créé. Connectez-vous." };
      await navigate("/auth/connexion", { state });
    },
  });
  if (create.isSuccess && sendsMessages) return <MessageEnvoye />;
  const errors = fieldsOf(create.error);
  return (
    <>
      <title>Créer un compte | {{name}}</title>
      <h1>Créer un compte</h1>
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
          libelle="Adresse électronique"
          type="email"
          aide="Par exemple nom@exemple.fr"
          autoComplete="username"
          erreur={errors.email}
        />
        {sendsMessages ? (
          <p>
            Vous choisirez votre mot de passe en ouvrant le lien envoyé à cette
            adresse.
          </p>
        ) : (
          <Champ
            nom="password"
            libelle="Mot de passe"
            type="password"
            aide="12 caractères au moins. Une phrase convient bien."
            autoComplete="new-password"
            erreur={errors.password}
          />
        )}
        <Bouton enCours={create.isPending}>
          {sendsMessages ? "Recevoir le lien" : "Créer mon compte"}
        </Bouton>
      </form>
      <p>
        Déjà inscrit ? <Link to="/auth/connexion">Se connecter</Link>
      </p>
    </>
  );
}
