import Card from "@mui/material/Card";
import CardContent from "@mui/material/CardContent";
import type { ReactNode } from "react";

interface Props {
  titre: string;
  message: string;
  /** Action qui remplit la liste. */
  children?: ReactNode;
}

export function EtatVide({ titre, message, children }: Props) {
  return (
    <Card>
      <CardContent className="carte-contenu">
        <h2>{titre}</h2>
        <p>{message}</p>
        {children}
      </CardContent>
    </Card>
  );
}
