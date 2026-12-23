import { useMutation } from "@tanstack/react-query";
import { Link } from "react-router";

import { askForLink } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { text } from "../../api/form";
import { Alerte, Bouton, Champ } from "../../ui";
import { MessageEnvoye } from "./MessageEnvoye";

export function MotDePasseOublie() {
  const ask = useMutation({
    mutationFn: (form: FormData) => askForLink(text(form, "email")),
  });
  if (ask.isSuccess) return <MessageEnvoye />;
  return (
    <>
      <title>Mot de passe oublié | {{name}}</title>
      <h1>Mot de passe oublié</h1>
      <form
        className="formulaire"
        onSubmit={(event) => {
          event.preventDefault();
          ask.mutate(new FormData(event.currentTarget));
        }}
      >
        {ask.error && <Alerte genre="erreur">{ask.error.message}</Alerte>}
        <Champ
          nom="email"
          libelle="Adresse électronique"
          type="email"
          aide="Celle de votre compte"
          autoComplete="username"
          erreur={fieldsOf(ask.error).email}
        />
        <Bouton enCours={ask.isPending}>Recevoir un lien</Bouton>
      </form>
      <p>
        <Link to="/auth/connexion">Revenir à la connexion</Link>
      </p>
    </>
  );
}
