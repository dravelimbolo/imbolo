/** Relie les composants aux styles. Seul fichier de ui à changer avec le thème. */
export const classes = {
  bouton: {
    principal: "bouton bouton-principal",
    secondaire: "bouton bouton-secondaire",
    danger: "bouton bouton-danger",
    discret: "bouton bouton-discret",
  },
  champ: "champ",
  libelle: "",
  option: "champ-option",
  aide: "champ-aide",
  saisie: "",
  choix: "",
  erreur: "champ-erreur message",
  case: { cadre: "champ case", libelle: "", saisie: "" },
  apercu: "apercu",
  carte: "carte",
  cadre: "tableau",
  tableau: "",
  alerte: { erreur: "alerte alerte-erreur", succes: "alerte alerte-succes" },
  etatVide: "etat-vide",
  titre: "",
};

/** Importance d'une action. Un seul bouton principal par page. */
export type Genre = keyof typeof classes.bouton;
