/** Commandes proposées par la page de bienvenue. */

import { t } from "../api/language";

export interface Step {
  title: string;
  command: string;
  /** Fin de la commande, gardée d'un seul bloc sur un petit écran. */
  option?: string;
}

export const steps: Step[] = [
  { title: t("Ajouter les comptes et les rôles"), command: "fw add auth" },
  {
    title: t("Créer une première ressource"),
    command: "fw generate resource Produit nom:text prix:int",
    option: "--module catalogue",
  },
  { title: t("Préparer la base de données"), command: "fw migrate" },
  {
    title: t("Relancer l'application à chaque modification"),
    command: "fw serve",
  },
];

/** Commande entière, telle qu'elle est copiée. */
export const line = ({ command, option }: Step): string =>
  option ? `${command} ${option}` : command;
