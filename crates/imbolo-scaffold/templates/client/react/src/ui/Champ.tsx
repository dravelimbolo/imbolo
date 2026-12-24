import { type ComponentProps, useState } from "react";

import { type Choice, withCurrent } from "../api/choices";
import { t } from "../api/language";
import { classes } from "./classes";

interface Props extends Omit<
  ComponentProps<"input">,
  "name" | "required" | "defaultValue"
> {
  nom: string;
  libelle: string;
  valeur?: string | number | null;
  aide?: string;
  /** Message de l'API pour ce champ. */
  erreur?: string;
  facultatif?: boolean;
  /** Saisie d'une recherche : jamais obligatoire. */
  filtre?: boolean;
}

export function Champ({
  nom,
  libelle,
  valeur,
  aide,
  erreur,
  facultatif = false,
  filtre = false,
  ...others
}: Props) {
  const descriptions = [
    aide && `${nom}-aide`,
    erreur && `${nom}-erreur`,
  ].filter(Boolean);
  return (
    <div className={classes.champ}>
      <Libelle nom={nom} libelle={libelle} facultatif={facultatif && !filtre} />
      {aide && (
        <p className={classes.aide} id={`${nom}-aide`}>
          {aide}
        </p>
      )}
      <input
        className={classes.saisie}
        id={nom}
        name={nom}
        defaultValue={valeur ?? undefined}
        autoComplete="off"
        required={!facultatif && !filtre}
        aria-invalid={erreur ? true : undefined}
        aria-describedby={descriptions.join(" ") || undefined}
        {...others}
      />
      {erreur && (
        <p className={classes.erreur} id={`${nom}-erreur`}>
          {erreur}
        </p>
      )}
    </div>
  );
}

function Libelle({
  nom,
  libelle,
  facultatif,
}: Pick<Props, "nom" | "libelle" | "facultatif">) {
  return (
    <label className={classes.libelle} htmlFor={nom}>
      {libelle}
      {facultatif && (
        <span className={classes.option}> {t("(facultatif)")}</span>
      )}
    </label>
  );
}

interface CaseProps {
  nom: string;
  libelle: string;
  valeur?: boolean;
}

export function Case({ nom, libelle, valeur = false }: CaseProps) {
  return (
    <div className={classes.case.cadre}>
      <label className={classes.case.libelle}>
        <input
          className={classes.case.saisie}
          name={nom}
          type="checkbox"
          defaultChecked={valeur}
        />{" "}
        {libelle}
      </label>
    </div>
  );
}

interface OuiNonProps {
  nom: string;
  libelle: string;
  valeur?: boolean | null;
  /** Saisie d'une recherche : jamais obligatoire. */
  filtre?: boolean;
}

/** Oui, non ou aucune réponse. Une case ne distingue pas les deux derniers. */
export function OuiNon({ nom, libelle, valeur, filtre = false }: OuiNonProps) {
  return (
    <div className={classes.champ}>
      <Libelle nom={nom} libelle={libelle} facultatif={!filtre} />
      <select
        className={classes.choix}
        id={nom}
        name={nom}
        defaultValue={valeur?.toString() ?? ""}
      >
        <option value="">{filtre ? t("Tous") : t("Non renseigné")}</option>
        <option value="true">{t("Oui")}</option>
        <option value="false">{t("Non")}</option>
      </select>
    </div>
  );
}

interface ChoixProps {
  nom: string;
  libelle: string;
  /** Identifiant enregistré, et son nom. */
  valeur?: number | null;
  texte?: string | null;
  /** Absents pendant le chargement. */
  choix?: readonly Choice[];
  erreur?: string;
  facultatif?: boolean;
  /** Saisie d'une recherche : jamais obligatoire. */
  filtre?: boolean;
}

/** Un élément parmi d'autres. Celui déjà enregistré est toujours proposé. */
export function Choix({
  nom,
  libelle,
  valeur,
  texte,
  choix,
  erreur,
  facultatif = false,
  filtre = false,
}: ChoixProps) {
  const [chosen, setChosen] = useState(valeur?.toString() ?? "");
  return (
    <div className={classes.champ}>
      <Libelle nom={nom} libelle={libelle} facultatif={facultatif && !filtre} />
      <select
        className={classes.choix}
        id={nom}
        name={nom}
        value={chosen}
        onChange={(event) => setChosen(event.target.value)}
        required={!facultatif && !filtre}
        aria-invalid={erreur ? true : undefined}
        aria-describedby={erreur ? `${nom}-erreur` : undefined}
      >
        <option value="">
          {filtre ? t("Tous") : facultatif ? t("Non renseigné") : t("Choisir")}
        </option>
        {withCurrent(choix, valeur, texte).map(({ id, label }) => (
          <option key={id} value={id}>
            {label}
          </option>
        ))}
      </select>
      {erreur && (
        <p className={classes.erreur} id={`${nom}-erreur`}>
          {erreur}
        </p>
      )}
    </div>
  );
}
