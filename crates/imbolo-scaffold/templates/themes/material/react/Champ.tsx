import Box from "@mui/material/Box";
import Checkbox from "@mui/material/Checkbox";
import FormControlLabel from "@mui/material/FormControlLabel";
import InputAdornment from "@mui/material/InputAdornment";
import TextField from "@mui/material/TextField";
import { type ComponentProps, useState } from "react";

import { type Choice, withCurrent } from "../api/choices";
import { shownChoice } from "../api/display";
import { t } from "../api/language";
import { Oeil } from "./Oeil";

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

const fullLabel = (libelle: string, facultatif: boolean) =>
  facultatif ? `${libelle} ${t("(facultatif)")}` : libelle;

/** Aide, puis message de l'API. */
const helper = (aide?: string, erreur?: string) =>
  (aide ?? erreur) && (
    <>
      {aide}
      {erreur && (
        <Box component="span" className="message" sx={{ display: "block" }}>
          {erreur}
        </Box>
      )}
    </>
  );

export function Champ({
  nom,
  libelle,
  valeur,
  aide,
  erreur,
  facultatif = false,
  filtre = false,
  type,
  ...others
}: Props) {
  const [visible, setVisible] = useState(false);
  return (
    <TextField
      id={nom}
      name={nom}
      type={visible ? "text" : type}
      label={fullLabel(libelle, facultatif && !filtre)}
      defaultValue={valeur ?? undefined}
      required={!facultatif && !filtre}
      error={Boolean(erreur)}
      helperText={helper(aide, erreur)}
      fullWidth
      slotProps={{
        // Seuls les champs facultatifs sont signalés.
        inputLabel: { shrink: true, required: false },
        htmlInput: { autoComplete: "off", ...others },
        input: {
          endAdornment: type === "password" && (
            <InputAdornment position="end">
              <Oeil nom={nom} visible={visible} onChange={setVisible} />
            </InputAdornment>
          ),
        },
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
  /** Saisie d'une recherche : jamais obligatoire. */
  filtre?: boolean;
}

/** Oui, non ou aucune réponse. Une case ne distingue pas les deux derniers. */
export function OuiNon({ nom, libelle, valeur, filtre = false }: OuiNonProps) {
  return (
    <TextField
      id={nom}
      name={nom}
      label={fullLabel(libelle, !filtre)}
      defaultValue={valeur?.toString() ?? ""}
      fullWidth
      select
      slotProps={{ inputLabel: { shrink: true }, select: { native: true } }}
    >
      <option value="">{filtre ? t("Tous") : t("Non renseigné")}</option>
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
    <TextField
      id={nom}
      name={nom}
      label={fullLabel(libelle, facultatif && !filtre)}
      value={chosen}
      onChange={(event) => setChosen(event.target.value)}
      required={!facultatif && !filtre}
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
      <option value="">
        {filtre ? t("Tous") : facultatif ? t("Non renseigné") : t("Choisir")}
      </option>
      {withCurrent(choix, valeur, texte).map(({ id, label }) => (
        <option key={id} value={id}>
          {label}
        </option>
      ))}
    </TextField>
  );
}

interface ZoneProps {
  nom: string;
  libelle: string;
  valeur?: string | null;
  aide?: string;
  /** Message de l'API pour ce champ. */
  erreur?: string;
  facultatif?: boolean;
}

/** Texte de plusieurs lignes. */
export function Zone({
  nom,
  libelle,
  valeur,
  aide,
  erreur,
  facultatif = false,
}: ZoneProps) {
  return (
    <TextField
      id={nom}
      name={nom}
      label={fullLabel(libelle, facultatif)}
      defaultValue={valeur ?? ""}
      required={!facultatif}
      error={Boolean(erreur)}
      helperText={helper(aide, erreur)}
      fullWidth
      multiline
      minRows={6}
      slotProps={{ inputLabel: { shrink: true, required: false } }}
    />
  );
}

interface ListeDeroulanteProps extends ZoneProps {
  /** Valeurs fixes : `en_attente` s'affiche « En attente ». */
  valeurs: readonly string[];
  /** Saisie d'une recherche : jamais obligatoire. */
  filtre?: boolean;
}

/** Une valeur parmi des valeurs fixes. */
export function ListeDeroulante({
  nom,
  libelle,
  valeurs,
  valeur,
  aide,
  erreur,
  facultatif = false,
  filtre = false,
}: ListeDeroulanteProps) {
  return (
    <TextField
      id={nom}
      name={nom}
      label={fullLabel(libelle, facultatif && !filtre)}
      defaultValue={valeur ?? ""}
      required={!facultatif && !filtre}
      error={Boolean(erreur)}
      helperText={helper(aide, erreur)}
      fullWidth
      select
      slotProps={{
        inputLabel: { shrink: true, required: false },
        select: { native: true },
      }}
    >
      <option value="">
        {filtre ? t("Tous") : facultatif ? t("Non renseigné") : t("Choisir")}
      </option>
      {valeurs.map((element) => (
        <option key={element} value={element}>
          {shownChoice(element)}
        </option>
      ))}
    </TextField>
  );
}
