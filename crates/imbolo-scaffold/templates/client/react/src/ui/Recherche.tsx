import { t } from "../api/language";
import { Icone } from "./Icone";

interface Props {
  libelle: string;
  valeur?: string;
}

/** Texte à chercher dans une liste. */
export function Recherche({ libelle, valeur }: Props) {
  return (
    <div className="loupe">
      <input
        id="search"
        name="search"
        type="search"
        autoComplete="off"
        defaultValue={valeur}
        aria-label={libelle}
        placeholder={libelle}
      />
      <button type="submit" aria-label={t("Rechercher")}>
        <Icone nom="search" />
      </button>
    </div>
  );
}
