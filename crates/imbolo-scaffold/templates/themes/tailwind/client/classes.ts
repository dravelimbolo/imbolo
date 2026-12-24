const bouton =
  "inline-flex min-h-12 cursor-pointer items-center justify-center rounded-bouton border px-6 py-2 text-center font-semibold no-underline";
const saisie =
  "min-h-12 w-full rounded-champ border border-bordure bg-surface px-3 py-2 aria-invalid:border-2 aria-invalid:border-erreur";
const bloc = "rounded-bloc border border-separateur bg-surface";
const alerte = "grid gap-1 rounded-bloc border-s-4 border-current p-4";

/** Relie les composants à Tailwind. Seul fichier de ui à changer avec le thème. */
export const classes = {
  bouton: {
    principal: `${bouton} border-transparent bg-action text-action-texte hover:bg-action-survol`,
    secondaire: `${bouton} border-secondaire-bordure bg-secondaire text-texte hover:bg-secondaire-survol`,
    danger: `${bouton} border-transparent bg-erreur text-erreur-texte hover:bg-erreur-survol`,
    discret: "inline-flex min-h-12 cursor-pointer items-center hover:underline",
  },
  champ: "grid gap-1",
  libelle: "font-semibold",
  option: "text-sm font-normal text-discret",
  aide: "text-sm text-discret",
  saisie,
  choix: saisie,
  erreur: "message text-sm font-semibold text-erreur",
  case: {
    cadre: "",
    libelle: "flex min-h-12 items-center gap-3 font-semibold",
    saisie: "size-6 accent-action",
  },
  apercu: "apercu",
  carte: `${bloc} grid content-start gap-3 p-6`,
  cadre: "tableau",
  tableau: "",
  alerte: {
    erreur: `${alerte} bg-erreur-fond text-erreur`,
    succes: `${alerte} bg-succes-fond text-succes`,
  },
  etatVide: `${bloc} grid justify-items-start gap-3 px-6 py-8`,
  titre: "",
};

/** Importance d'une action. Un seul bouton principal par page. */
export type Genre = keyof typeof classes.bouton;
