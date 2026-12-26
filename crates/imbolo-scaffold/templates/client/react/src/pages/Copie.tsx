import { type RefObject, useEffect, useRef, useState } from "react";

import { t } from "../api/language";
import { copy, type Outcome, SHOWN } from "../ui/clipboard";

interface Props {
  text: string;
  /** Nom lu par un lecteur d'écran. */
  name: string;
  /** Confirmation lue par un lecteur d'écran. */
  done: string;
  source: RefObject<HTMLElement | null>;
}

/** Bouton « Copier » et son résultat. */
export function Copie({ text, name, done, source }: Props) {
  const [outcome, setOutcome] = useState<Outcome>("repos");
  const timer = useRef(0);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  async function run() {
    window.clearTimeout(timer.current);
    if (!source.current) return;
    if (!(await copy(text, source.current))) return setOutcome("echec");
    setOutcome("reussite");
    timer.current = window.setTimeout(() => setOutcome("repos"), SHOWN);
  }

  const isDone = outcome === "reussite";
  return (
    <>
      <button
        type="button"
        className={isDone ? "copier copie-reussie" : "copier"}
        aria-label={isDone ? t("Copié") : name}
        onClick={() => void run()}
      >
        <span>{isDone ? t("Copié") : t("Copier")}</span>
      </button>
      <p
        role="status"
        className={outcome === "echec" ? "aide-copie" : "discret"}
      >
        {isDone && done}
        {outcome === "echec" &&
          t(
            "Copie automatique indisponible. Utilisez Ctrl+C, ⌘C ou le menu Copier.",
          )}
      </p>
    </>
  );
}
