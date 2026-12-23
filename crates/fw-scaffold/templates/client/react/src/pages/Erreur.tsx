/** Remplace un écran qui n'a pas pu s'afficher. */
export function Erreur() {
  return (
    <>
      <title>Erreur | {{name}}</title>
      <h1>Cette page n'a pas pu s'afficher</h1>
      <p>
        Recharger la page suffit souvent, par exemple après une mise à jour.
      </p>
      <div className="actions">
        {/* Un vrai chargement, et non une navigation interne. */}
        <a className="bouton bouton-principal" href={window.location.href}>
          Recharger la page
        </a>
      </div>
    </>
  );
}
