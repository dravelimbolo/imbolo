import planche from "./icones.svg";

/** Dessin de Lucide. Il accompagne un texte et n'est jamais lu. */
export function Icone({ nom = "layers" }: { nom?: string }) {
  return (
    <svg className="icone" aria-hidden="true">
      <use href={`${planche}#${nom}`} />
    </svg>
  );
}
