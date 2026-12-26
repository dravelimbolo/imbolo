import { useRef, useState } from "react";

import { boxesOf, digitsOf, moveToEnd } from "../api/digits";
import { t } from "../api/language";
import { classes } from "./classes";

interface Props {
  nom: string;
  /** Message de l'API pour ce champ. */
  erreur?: string;
  facultatif?: boolean;
}

/** Code du téléphone, dans six cases, ou code de secours. La saisie reste un seul champ. */
export function Code({ nom, erreur, facultatif = false }: Props) {
  const [isBackup, setBackup] = useState(false);
  const [code, setCode] = useState("");
  const field = useRef<HTMLInputElement>(null);
  const toEnd = isBackup ? undefined : moveToEnd;
  return (
    <div className={classes.champ}>
      <label className={classes.libelle} htmlFor={nom}>
        {isBackup ? t("Code de secours") : t("Code à 6 chiffres")}
      </label>
      <p className={classes.aide} id={`${nom}-aide`}>
        {isBackup
          ? t("Un des codes gardés à l'activation. Il ne sert qu'une fois.")
          : t("Il s'affiche dans l'application de votre téléphone.")}
      </p>
      <div className={isBackup ? "chiffres" : "chiffres en-cases"}>
        <input
          ref={field}
          className={isBackup ? classes.saisie : undefined}
          id={nom}
          name={nom}
          value={code}
          inputMode={isBackup ? "text" : "numeric"}
          autoComplete="one-time-code"
          required={!facultatif}
          aria-invalid={erreur ? true : undefined}
          aria-describedby={
            erreur ? `${nom}-aide ${nom}-erreur` : `${nom}-aide`
          }
          onChange={({ target }) =>
            setCode(isBackup ? target.value : digitsOf(target.value))
          }
          onFocus={toEnd}
          onClick={toEnd}
          onKeyUp={toEnd}
        />
        <div className="cases-code" aria-hidden="true">
          {boxesOf(code).map(({ rank, digit, active }) => (
            <span key={rank} className={active ? "active" : undefined}>
              {digit}
            </span>
          ))}
        </div>
      </div>
      <button
        className="autre"
        type="button"
        onClick={() => {
          setBackup(!isBackup);
          setCode("");
          field.current?.focus();
        }}
      >
        {isBackup
          ? t("Utiliser le code du téléphone")
          : t("Utiliser un code de secours")}
      </button>
      {erreur && (
        <p className={classes.erreur} id={`${nom}-erreur`}>
          {erreur}
        </p>
      )}
    </div>
  );
}
