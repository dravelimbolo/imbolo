import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useParams } from "react-router";

import { shown } from "../../../api/display";
import type { Notice } from "../../../app/screen";
import { Alerte, Bouton, LienBouton } from "../../../ui";
import { remove } from "./data";
import { itemOf, KEY } from "./queries";

const PATH = "/{{module}}/{{plural}}";

export function Suppression() {
  const { id = "" } = useParams();
  const queries = useQueryClient();
  const navigate = useNavigate();
  const { data: item, error } = useQuery(itemOf(id));
  const send = useMutation({
    mutationFn: () => remove(id),
    onSuccess: async () => {
      const notice = "L'élément est supprimé.";
      await navigate(PATH, { state: { notice } satisfies Notice });
      queries.removeQueries({ queryKey: itemOf(id).queryKey });
      await queries.invalidateQueries({ queryKey: KEY });
    },
  });
  const problem = send.error ?? error;
  return (
    <>
      <title>{{label}} : suppression | {{project}}</title>
      <h1>Supprimer cet élément ?</h1>
      {problem && <Alerte genre="erreur">{problem.message}</Alerte>}
      {!item && !error && <p role="status">Chargement…</p>}
      {item && (
        <>
          <p>Cette action est définitive.</p>
          <dl className="carte">
{{details}}          </dl>
          <div className="actions">
            <Bouton
              genre="danger"
              type="button"
              enCours={send.isPending}
              onClick={() => send.mutate()}
            >
              Supprimer l'élément
            </Bouton>
            <LienBouton to={PATH} genre="secondaire">
              Garder l'élément
            </LienBouton>
          </div>
        </>
      )}
    </>
  );
}
