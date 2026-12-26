import { useEffect, useRef } from "react";

import { t } from "../api/language";
import { Icone } from "./Icone";

interface Props {
  /** Nom de la saisie à afficher. */
  nom: string;
  visible: boolean;
  onChange: (visible: boolean) => void;
}

/** Affiche un mot de passe à la demande. Il est masqué de nouveau à l'envoi. */
export function Oeil({ nom, visible, onChange }: Props) {
  const button = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    // Le navigateur ne doit pas retenir la saisie comme un texte ordinaire.
    const form = button.current?.form;
    const hide = () => onChange(false);
    form?.addEventListener("submit", hide);
    return () => form?.removeEventListener("submit", hide);
  }, [onChange]);
  return (
    <button
      ref={button}
      className="oeil"
      type="button"
      aria-label={t("Afficher le mot de passe")}
      aria-controls={nom}
      aria-pressed={visible}
      onClick={() => onChange(!visible)}
    >
      <Icone nom="eye" />
      <Icone nom="eye-off" />
    </button>
  );
}
