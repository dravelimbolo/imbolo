import { API, ApiError } from "./call";
import { t } from "./language";
import { hasAccounts, hasAdministration } from "../generated/settings";

/** Personne connectée. */
export interface Session {
  id: number;
  roles: string[];
  /** Droits de ses groupes et droits directs. Un administrateur les a tous. */
  permissions: string[];
}

/** Actions permises sur une ressource. */
export interface Rights {
  add: boolean;
  change: boolean;
  remove: boolean;
}

type Visitor = Session | null | undefined;

/** Rend null si personne n'est connecté, ou si le projet n'a pas de comptes. */
export async function readSession(): Promise<Session | null> {
  if (!hasAccounts) return null;
  const response = await fetch(`${API}/auth/moi`).catch(() => null);
  if (response?.ok) return (await response.json()) as Session;
  if (response?.status === 401) return null;
  const status = response?.status ?? 0;
  throw new ApiError(status, t("la session n'a pas pu être vérifiée"));
}

export async function signOut(): Promise<void> {
  const request = fetch(`${API}/auth/deconnexion`, { method: "POST" });
  const status = (await request.catch(() => null))?.status ?? 0;
  // 401 : la session était déjà terminée.
  if (status !== 204 && status !== 401)
    throw new ApiError(status, t("la déconnexion a échoué"));
}

/**
 * Indique s'il faut montrer une action réservée à un rôle.
 * Sert à l'affichage : l'API vérifie toujours les droits.
 */
export function hasRole(session: Visitor, role: string): boolean {
  return session?.roles.includes(role) ?? false;
}

/** Indique s'il faut montrer une action réservée à un droit. */
export function can(session: Visitor, permission: string): boolean {
  return (
    hasRole(session, "admin") ||
    (session?.permissions.includes(permission) ?? false)
  );
}

/** Indique s'il faut montrer le lien vers l'espace d'administration. */
export function canAdminister(session: Visitor): boolean {
  return hasAdministration && can(session, "administration.ouvrir");
}

/** Lit les droits d'écriture sur une ressource, comme `catalogue.produits`. */
export function rightsOn(session: Visitor, resource: string): Rights {
  return {
    add: can(session, `${resource}.ajouter`),
    change: can(session, `${resource}.modifier`),
    remove: can(session, `${resource}.supprimer`),
  };
}

/** Indique si le menu doit montrer un écran. */
export function canOpen(
  session: Visitor,
  screen: { isPublic: boolean; permission?: string },
): boolean {
  if (screen.isPublic) return true;
  if (!session) return false;
  return !screen.permission || can(session, screen.permission);
}
