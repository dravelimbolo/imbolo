import Alert from "@mui/material/Alert";
import AlertTitle from "@mui/material/AlertTitle";
import type { ReactNode } from "react";

import { t } from "../api/language";

interface Props {
  genre: "erreur" | "succes";
  children: ReactNode;
}

export function Alerte({ genre, children }: Props) {
  const isError = genre === "erreur";
  return (
    <Alert
      severity={isError ? "error" : "success"}
      role={isError ? "alert" : "status"}
      sx={{
        borderRadius: "var(--arrondi)",
        backgroundColor: `var(--couleur-${genre}-fond)`,
        color: `var(--couleur-${genre})`,
        "& .MuiAlert-icon": { color: "inherit" },
      }}
    >
      <AlertTitle>{isError ? t("À corriger") : t("C'est fait")}</AlertTitle>
      <p className="message">{children}</p>
    </Alert>
  );
}
