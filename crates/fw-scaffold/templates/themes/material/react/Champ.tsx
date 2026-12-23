import Box from "@mui/material/Box";
import Checkbox from "@mui/material/Checkbox";
import FormControlLabel from "@mui/material/FormControlLabel";
import TextField from "@mui/material/TextField";
import { type ComponentProps, useState } from "react";

import { type Choice, withCurrent } from "../api/choices";
import { t } from "../api/language";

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
}

const fullLabel = (libelle: string, facultatif: boolean) =>
  facultatif ? `${libelle} ${t("(facultatif)")}` : libelle;

export function Champ({
  nom,
  libelle,
  valeur,
  aide,
  erreur,
  facultatif = false,
  ...others
}: Props) {
  const message = erreur && (
    <Box component="span" className="message" sx={{ display: "block" }}>
      {erreur}
    </Box>
  );
  return (
    <TextField
      id={nom}
      name={nom}
      label={fullLabel(libelle, facultatif)}
      defaultValue={valeur ?? undefined}
      required={!facultatif}
      error={Boolean(erreur)}
      helperText={
        (aide ?? erreur) && (
          <>
            {aide}
            {message}
          </>
        )
      }
      fullWidth
      slotProps={{
        // Seuls les champs facultatifs sont signalés.
        inputLabel: { shrink: true, required: false },
        htmlInput: { autoComplete: "off", ...others },
      }}
    />
  );
}

interface CaseProps {
  nom: string;
  libelle: string;
  valeur?: boolean;
}

export function Case({ nom, libelle, valeur = false }: CaseProps) {
  return (
    <FormControlLabel
      control={<Checkbox name={nom} defaultChecked={valeur} />}
      label={libelle}
      sx={{ minHeight: "var(--cible)" }}
    />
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
    <TextField
      id={nom}
      name={nom}
      label={fullLabel(libelle, true)}
      defaultValue={valeur?.toString() ?? ""}
      fullWidth
      select
      slotProps={{ inputLabel: { shrink: true }, select: { native: true } }}
    >
      <option value="">{t("Non renseigné")}</option>
      <option value="true">{t("Oui")}</option>
      <option value="false">{t("Non")}</option>
    </TextField>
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
}: ChoixProps) {
  const [chosen, setChosen] = useState(valeur?.toString() ?? "");
  return (
    <TextField
      id={nom}
      name={nom}
      label={fullLabel(libelle, facultatif)}
      value={chosen}
      onChange={(event) => setChosen(event.target.value)}
      required={!facultatif}
      error={Boolean(erreur)}
      helperText={
        erreur && (
          <Box component="span" className="message" sx={{ display: "block" }}>
            {erreur}
          </Box>
        )
      }
      fullWidth
      select
      slotProps={{
        inputLabel: { shrink: true, required: false },
        select: { native: true },
      }}
    >
      <option value="">{facultatif ? t("Non renseigné") : t("Choisir")}</option>
      {withCurrent(choix, valeur, texte).map(({ id, label }) => (
        <option key={id} value={id}>
          {label}
        </option>
      ))}
    </TextField>
  );
}
