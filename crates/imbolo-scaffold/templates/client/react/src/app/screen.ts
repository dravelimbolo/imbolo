import type { RouteObject } from "react-router";

/** Groupe d'écrans, ajouté au menu et à la navigation par fw. */
export interface Screen {
  /** Texte du menu. */
  title: string;
  /** Dessin de Lucide, pris dans ui/icones.svg. */
  icon?: string;
  /** Adresse, sans barre au début. */
  path: string;
  /** Vrai si l'écran s'ouvre sans connexion. */
  isPublic: boolean;
  /** Droit nécessaire pour voir l'écran. Sans lui, il quitte le menu. */
  permission?: string;
  routes: RouteObject[];
}

/** Message affiché par l'écran suivant, transmis avec navigate(…, { state }). */
export interface Notice {
  notice: string;
}
