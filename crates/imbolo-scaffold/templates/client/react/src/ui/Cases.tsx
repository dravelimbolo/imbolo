import { type Choice, withLinked } from "../api/choices";
import { t } from "../api/language";
import { classes } from "./classes";

interface Props {
  nom: string;
  libelle: string;
  /** Identifiants enregistrés, et leurs noms dans le même ordre. */
  valeurs?: readonly number[];
  textes?: readonly string[];
  /** Absents pendant le chargement. */
  choix?: readonly Choice[];
  erreur?: string;
}

/** Plusieurs éléments à cocher. Ceux déjà enregistrés sont toujours proposés. */
export function Cases({ nom, libelle, valeurs, textes, choix, erreur }: Props) {
  const proposed = withLinked(choix, valeurs, textes);
  return (
    <fieldset
      className={classes.champ}
      aria-describedby={erreur ? `${nom}-erreur` : undefined}
    >
      <legend className={classes.libelle}>
        {libelle}
        <span className={classes.option}> {t("(facultatif)")}</span>
      </legend>
      {choix && proposed.length === 0 && (
        <p className={classes.aide}>{t("Aucun choix pour le moment")}</p>
      )}
      {proposed.map(({ id, label }) => (
        <div key={id} className={classes.case.cadre}>
          <label className={classes.case.libelle}>
            <input
              className={classes.case.saisie}
              name={nom}
              type="checkbox"
              value={id}
              defaultChecked={valeurs?.includes(id)}
            />{" "}
            {label}
          </label>
        </div>
      ))}
      {erreur && (
        <p className={classes.erreur} id={`${nom}-erreur`}>
          {erreur}
        </p>
      )}
    </fieldset>
  );
}
