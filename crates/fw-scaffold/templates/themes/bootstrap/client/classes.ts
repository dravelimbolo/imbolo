/** Relie les composants à Bootstrap. Seul fichier de ui à changer avec le thème. */
export const classes = {
  bouton: {
    principal: "btn btn-primary",
    secondaire: "btn btn-outline-secondary",
    danger: "btn btn-danger",
    discret: "btn btn-link",
  },
  champ: "",
  libelle: "form-label fw-semibold",
  option: "form-text fw-normal",
  aide: "form-text mt-0 mb-1",
  saisie: "form-control",
  choix: "form-select",
  erreur: "invalid-feedback d-block message",
  case: {
    cadre: "form-check ps-0",
    libelle: "form-check-label",
    saisie: "form-check-input",
  },
  apercu: "img-fluid rounded",
  carte: "card card-body gap-3",
  cadre: "tableau table-responsive",
  tableau: "table align-middle caption-top mb-0",
  alerte: {
    erreur: "alert alert-danger mb-0",
    succes: "alert alert-success mb-0",
  },
  etatVide: "card card-body align-items-start gap-3",
  titre: "card-title",
};

/** Importance d'une action. Un seul bouton principal par page. */
export type Genre = keyof typeof classes.bouton;
