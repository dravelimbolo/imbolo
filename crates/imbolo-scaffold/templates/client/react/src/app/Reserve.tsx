import { Navigate, Outlet, useLocation } from "react-router";

import { t } from "../api/language";
import { Alerte } from "../ui";
import { useSession } from "./session";

/** Écrans réservés aux personnes connectées. */
export function Reserve() {
  const session = useSession();
  const { pathname, search } = useLocation();
  if (session.isPending) return <p role="status">{t("Chargement…")}</p>;
  if (session.isError)
    return <Alerte genre="erreur">{session.error.message}</Alerte>;
  if (session.data === null) {
    const next = new URLSearchParams({ suite: pathname + search });
    return <Navigate to={`/auth/connexion?${next}`} replace />;
  }
  return <Outlet />;
}
