import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useParams } from "react-router";

import { t } from "../../../api/language";
import type { Notice } from "../../../app/screen";
import { Alerte, Bouton, LienBouton } from "../../../ui";
import { Details } from "./Champs";
import { remove } from "./data";
import { itemOf, KEY } from "./queries";

const PATH = "/{{module}}/{{plural}}";

export function Suppression() {
  const { id = "" } = useParams();
  const queries = useQueryClient();
  const navigate = useNavigate();
  const send = useMutation({
    mutationFn: () => remove(id),
    onSuccess: async () => {
      const notice = t("L'élément est supprimé.");
      await navigate(PATH, { state: { notice } satisfies Notice });
      queries.removeQueries({ queryKey: itemOf(id).queryKey });
      await queries.invalidateQueries({ queryKey: KEY });
    },
  });
  // Un élément supprimé ne se relit pas : l'API répondrait 404.
  const { data: item, error } = useQuery({
    ...itemOf(id),
    enabled: send.isIdle,
  });
  const problem = send.error ?? error;
  return (
    <>
      <title>{`${t("{{label}}")} : ${t("suppression")} | {{project}}`}</title>
      <h1>{t("Supprimer cet élément ?")}</h1>
      {problem && <Alerte genre="erreur">{problem.message}</Alerte>}
      {!item && !error && <p role="status">{t("Chargement…")}</p>}
      {item && (
        <>
          <p>{t("Cette action est définitive.")}</p>
          <Details item={item} />
          <div className="actions">
            <Bouton
              genre="danger"
              type="button"
              enCours={send.isPending}
              onClick={() => send.mutate()}
            >
              {t("Supprimer l'élément")}
            </Bouton>
            <LienBouton to={PATH} genre="secondaire">
              {t("Garder l'élément")}
            </LienBouton>
          </div>
        </>
      )}
    </>
  );
}
