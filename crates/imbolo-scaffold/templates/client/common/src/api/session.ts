import { API, ApiError } from "./call";
import { t } from "./language";
import { hasAccounts } from "../generated/settings";

/** Personne connectée. */
export interface Session {
  id: number;
  roles: string[];
}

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
export function hasRole(session: Session | null | undefined, role: string) {
  return session?.roles.includes(role) ?? false;
}
