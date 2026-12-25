import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useParams } from "react-router";

import { chosenFile } from "../../../api/form";
import type { FileInfo } from "../../../api/generated";
import { t } from "../../../api/language";
{{role_import}}import { Alerte, Apercu, Bouton, Fichier, LienBouton } from "../../../ui";
import { addressOf, change, type FileField, files, isImage } from "./fichiers";
import { itemOf, KEY } from "./queries";

const PATH = "/{{module}}/{{plural}}";

{{react_file_screens}}
function Ecran({ champ }: { champ: FileField }) {
  const { id = "" } = useParams();
  const { data: item, error, dataUpdatedAt } = useQuery(itemOf(id));
{{rights}}  const title = `${t("{{label}}")} : ${files[champ].label}`;
  const file = item?.[champ];
  return (
    <>
      <title>{`${title} | {{project}}`}</title>
      <h1>{title}</h1>
      {error && <Alerte genre="erreur">{error.message}</Alerte>}
      {!item && !error && <p role="status">{t("Chargement…")}</p>}
      {item && !file && <p>{t("Aucun fichier")}</p>}
      {file && (
        <Contenu file={file} address={addressOf(id, champ, dataUpdatedAt)} />
      )}
      {item && rights.change && <Envoi id={id} champ={champ} hasFile={!!file} />}
    </>
  );
}

function Contenu({ file, address }: { file: FileInfo; address: string }) {
  return (
    <>
      {isImage(file) && <Apercu adresse={address} libelle={file.name} />}
      <p>
        <a href={address}>{file.name}</a>
      </p>
    </>
  );
}

interface EnvoiProps {
  id: string;
  champ: FileField;
  hasFile: boolean;
}

function Envoi({ id, champ, hasFile }: EnvoiProps) {
  const queries = useQueryClient();
  const send = useMutation({
    mutationFn: (file: File | null) => change(id, champ, file),
    onSuccess: () => queries.invalidateQueries({ queryKey: KEY }),
  });
  return (
    <>
      {send.error && <Alerte genre="erreur">{send.error.message}</Alerte>}
      {send.isSuccess && (
        <Alerte genre="succes">
          {t("Les modifications sont enregistrées.")}
        </Alerte>
      )}
      <form
        className="formulaire"
        onSubmit={(event) => {
          event.preventDefault();
          const form = event.currentTarget;
          const file = chosenFile(form, "fichier");
          if (file) send.mutate(file, { onSuccess: () => form.reset() });
        }}
      >
        <Fichier nom="fichier" libelle={t("Choisir un fichier")} />
        <div className="actions">
          <Bouton enCours={send.isPending}>{t("Envoyer le fichier")}</Bouton>
          <LienBouton to={PATH} genre="secondaire">
            {t("Revenir à la liste")}
          </LienBouton>
        </div>
      </form>
      {hasFile && (
        <div className="actions">
          <Bouton
            genre="danger"
            type="button"
            enCours={send.isPending}
            onClick={() => send.mutate(null)}
          >
            {t("Retirer le fichier")}
          </Bouton>
        </div>
      )}
    </>
  );
}
