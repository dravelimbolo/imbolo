import type { ReactNode } from "react";

interface Props {
  titre: string;
  children: ReactNode;
}

export function Carte({ titre, children }: Props) {
  return (
    <section className="carte">
      <h2>{titre}</h2>
      {children}
    </section>
  );
}
