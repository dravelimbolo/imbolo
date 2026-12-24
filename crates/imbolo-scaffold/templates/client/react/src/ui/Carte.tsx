import type { ReactNode } from "react";

import { classes } from "./classes";

interface Props {
  titre: string;
  children: ReactNode;
}

export function Carte({ titre, children }: Props) {
  return (
    <section className={classes.carte}>
      <h2 className={classes.titre}>{titre}</h2>
      {children}
    </section>
  );
}
