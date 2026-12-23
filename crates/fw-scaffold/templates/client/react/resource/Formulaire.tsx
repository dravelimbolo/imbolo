import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useParams } from "react-router";

import { fieldsOf } from "../../../api/call";
import type { Notice } from "../../../app/screen";
import { Alerte, Bouton, {{fields_import}}LienBouton } from "../../../ui";
import { type {{Name}}, read, save } from "./data";
import { itemOf, KEY } from "./queries";

const PATH = "/{{module}}/{{plural}}";

/** Ajout ou modification, selon la présence d'un identifiant dans l'adresse. */
export function Formulaire() {
  const { id } = useParams();
  const { data, error } = useQuery({
    ...itemOf(id ?? ""),
    enabled: id !== undefined,
  });
  const title = `{{label}} : ${id === undefined ? "ajout" : "modification"}`;
  return (
    <>
      <title>{`${title} | {{project}}`}</title>
      <h1>{title}</h1>
      {error && <Alerte genre="erreur">{error.message}</Alerte>}
      {id !== undefined && !data && !error && <p role="status">Chargement…</p>}
      {(id === undefined || data) && <Saisie key={id} id={id} item={data} />}
    </>
  );
}

function Saisie({ id, item }: { id: string | undefined; item?: {{Name}} }) {
  const queries = useQueryClient();
  const navigate = useNavigate();
  const send = useMutation({
    mutationFn: (form: FormData) => save(id, read(form)),
    onSuccess: async () => {
      await queries.invalidateQueries({ queryKey: KEY });
      const notice =
        id === undefined
          ? "L'élément est créé."
          : "Les modifications sont enregistrées.";
      await navigate(PATH, { state: { notice } satisfies Notice });
    },
  });
{{errors}}  return (
    <form
      className="formulaire"
      onSubmit={(event) => {
        event.preventDefault();
        send.mutate(new FormData(event.currentTarget));
      }}
    >
      {send.error && <Alerte genre="erreur">{send.error.message}</Alerte>}
{{inputs}}      <div className="actions">
        <Bouton enCours={send.isPending}>Enregistrer l'élément</Bouton>
        <LienBouton to={PATH} genre="secondaire">
          Annuler
        </LienBouton>
      </div>
    </form>
  );
}
