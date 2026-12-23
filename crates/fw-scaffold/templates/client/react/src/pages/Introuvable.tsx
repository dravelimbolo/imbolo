import { LienBouton } from "../ui";

export function Introuvable() {
  return (
    <>
      <title>Page introuvable | {{name}}</title>
      <h1>Page introuvable</h1>
      <p>Cette adresse ne correspond à aucune page.</p>
      <div className="actions">
        <LienBouton to="/">Revenir à l'accueil</LienBouton>
      </div>
    </>
  );
}
