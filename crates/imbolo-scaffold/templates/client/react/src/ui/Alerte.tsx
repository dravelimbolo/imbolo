import type { ReactNode } from "react";

import { t } from "../api/language";
import { classes } from "./classes";

interface Props {
  genre: "erreur" | "succes";
  children: ReactNode;
}

export function Alerte({ genre, children }: Props) {
  const isError = genre === "erreur";
  return (
    <div className={classes.alerte[genre]} role={isError ? "alert" : "status"}>
      <strong>{isError ? t("À corriger") : t("C'est fait")}</strong>
      <p className="message">{children}</p>
    </div>
  );
}
