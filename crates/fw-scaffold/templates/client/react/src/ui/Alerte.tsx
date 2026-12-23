import type { ReactNode } from "react";

interface Props {
  genre: "erreur" | "succes";
  children: ReactNode;
}

export function Alerte({ genre, children }: Props) {
  const isError = genre === "erreur";
  return (
    <div
      className={`alerte alerte-${genre}`}
      role={isError ? "alert" : "status"}
    >
      <strong>{isError ? "À corriger" : "C'est fait"}</strong>
      <p className="message">{children}</p>
    </div>
  );
}
