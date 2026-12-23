import type { ComponentProps } from "react";

interface Props extends Omit<ComponentProps<"input">, "name" | "required" | "defaultValue"> {
  nom: string;
  libelle: string;
  valeur?: string | number | null;
  aide?: string;
  /** Message de l'API pour ce champ. */
  erreur?: string;
  facultatif?: boolean;
}

export function Champ({
  nom,
  libelle,
  valeur,
  aide,
  erreur,
  facultatif = false,
  ...others
}: Props) {
  const descriptions = [
    aide && `${nom}-aide`,
    erreur && `${nom}-erreur`,
  ].filter(Boolean);
  return (
    <div className="champ">
      <Libelle nom={nom} libelle={libelle} facultatif={facultatif} />
      {aide && (
        <p className="champ-aide" id={`${nom}-aide`}>
          {aide}
        </p>
      )}
      <input
        id={nom}
        name={nom}
        defaultValue={valeur ?? undefined}
        autoComplete="off"
        required={!facultatif}
        aria-invalid={erreur ? true : undefined}
        aria-describedby={descriptions.join(" ") || undefined}
        {...others}
      />
      {erreur && (
        <p className="champ-erreur message" id={`${nom}-erreur`}>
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
    <label htmlFor={nom}>
      {libelle}
      {facultatif && <span className="champ-option"> (facultatif)</span>}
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
    <div className="champ case">
      <label>
        <input name={nom} type="checkbox" defaultChecked={valeur} /> {libelle}
      </label>
    </div>
  );
}

interface OuiNonProps {
  nom: string;
  libelle: string;
  valeur?: boolean | null;
}

/** Oui, non ou aucune réponse. Une case ne distingue pas les deux derniers. */
export function OuiNon({ nom, libelle, valeur }: OuiNonProps) {
  return (
    <div className="champ">
      <Libelle nom={nom} libelle={libelle} facultatif />
      <select id={nom} name={nom} defaultValue={valeur?.toString() ?? ""}>
        <option value="">Non renseigné</option>
        <option value="true">Oui</option>
        <option value="false">Non</option>
      </select>
    </div>
  );
}
