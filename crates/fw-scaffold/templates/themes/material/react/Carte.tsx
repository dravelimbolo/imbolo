import Card from "@mui/material/Card";
import CardContent from "@mui/material/CardContent";
import type { ReactNode } from "react";

interface Props {
  titre: string;
  children: ReactNode;
}

export function Carte({ titre, children }: Props) {
  return (
    <Card component="section">
      <CardContent className="carte-contenu">
        <h2>{titre}</h2>
        {children}
      </CardContent>
    </Card>
  );
}
