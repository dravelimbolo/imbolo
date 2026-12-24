import { classes } from "./classes";

/** Choix d'un fichier. */
export function Fichier({ nom, libelle }: { nom: string; libelle: string }) {
  return (
    <div className={classes.champ}>
      <label className={classes.libelle} htmlFor={nom}>
        {libelle}
      </label>
      <input
        className={classes.saisie}
        id={nom}
        name={nom}
        type="file"
        required
      />
    </div>
  );
}

/** Image envoyée par une personne. */
export function Apercu({
  adresse,
  libelle,
}: {
  adresse: string;
  libelle: string;
}) {
  return <img className={classes.apercu} src={adresse} alt={libelle} />;
}
