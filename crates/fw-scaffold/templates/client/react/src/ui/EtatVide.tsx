import type { ReactNode } from "react";

import { classes } from "./classes";

interface Props {
  titre: string;
  message: string;
  /** Action qui remplit la liste. */
  children?: ReactNode;
}

export function EtatVide({ titre, message, children }: Props) {
  return (
    <div className={classes.etatVide}>
      <h2 className={classes.titre}>{titre}</h2>
      <p>{message}</p>
      {children}
    </div>
  );
}
