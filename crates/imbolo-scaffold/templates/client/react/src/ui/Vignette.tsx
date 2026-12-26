import { Icone } from "./Icone";

/** Image d'un élément. Sans adresse, un dessin garde sa place. */
export function Vignette({ adresse }: { adresse?: string }) {
  if (!adresse)
    return (
      <span className="objet-image sans-image">
        <Icone nom="image" />
      </span>
    );
  return <img className="objet-image" src={adresse} alt="" loading="lazy" />;
}
