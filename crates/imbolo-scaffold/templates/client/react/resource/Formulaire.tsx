import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useParams } from "react-router";

{{errors_import}}import { t } from "../../../api/language";
import type { Notice } from "../../../app/screen";
import { Alerte, Bouton, Icone, LienBouton } from "../../../ui";
import { Saisies } from "./Champs";
import { type Item, read, save } from "./data";
import { itemOf, KEY } from "./queries";

const PATH = "/{{module}}/{{plural}}";

/** Ajout ou modification, selon la présence d'un identifiant dans l'adresse. */
export function Formulaire() {
  const { id } = useParams();
  const { data, error, isFetchedAfterMount } = useQuery({
    ...itemOf(id ?? ""),
    enabled: id !== undefined,
  });
  // Modifier une valeur gardée en mémoire effacerait les changements d'une autre personne.
  const isLoading = id !== undefined && !isFetchedAfterMount;
  const title = `${t("{{label}}")} : ${id === undefined ? t("ajout") : t("modification")}`;
  return (
    <>
      <title>{`${title} | {{project}}`}</title>
      <p className="retour">
        <Link to={PATH}>
          <Icone nom="arrow-left" />
          {t("{{title}}")}
        </Link>
      </p>
      <h1>{title}</h1>
      {error && <Alerte genre="erreur">{error.message}</Alerte>}
      {isLoading && <p role="status">{t("Chargement…")}</p>}
      {(id === undefined || (data && !isLoading)) && <Saisie key={id} id={id} item={data} />}
    </>
  );
}

function Saisie({ id, item }: { id: string | undefined; item?: Item }) {
  const queries = useQueryClient();
  const navigate = useNavigate();
  const send = useMutation({
    mutationFn: (form: FormData) => save(id, read(form)),
    onSuccess: async () => {
      await queries.invalidateQueries({ queryKey: KEY });
      const notice =
        id === undefined
          ? t("L'élément est créé.")
          : t("Les modifications sont enregistrées.");
      await navigate(PATH, { state: { notice } satisfies Notice });
    },
  });
  return (
    <form
      className="formulaire formulaire-large"
      onSubmit={(event) => {
        event.preventDefault();
        send.mutate(new FormData(event.currentTarget));
      }}
    >
      {send.error && <Alerte genre="erreur">{send.error.message}</Alerte>}
      <Saisies item={item ?? {}}{{errors_attribute}} />
      <div className="actions">
        <Bouton enCours={send.isPending}>{t("Enregistrer l'élément")}</Bouton>
        <LienBouton to={PATH} genre="secondaire">
          {t("Annuler")}
        </LienBouton>
      </div>
    </form>
  );
}
