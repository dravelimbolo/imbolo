import { useMutation, useQueryClient } from "@tanstack/react-query";
import { NavLink, useNavigate } from "react-router";

import { refreshLanguage, t } from "../api/language";
import { canOpen, signOut } from "../api/session";
import { accounts, screens } from "../generated/screens";
import { Bouton } from "../ui";
import { useSession } from "./session";

export function Menu() {
  const { data: session } = useSession();
  const links = screens.filter((screen) => canOpen(session, screen));
  if (links.length === 0 && accounts.length === 0) return null;
  return (
    <nav className="navigation" aria-label={t("Menu principal")}>
      {links.map(({ path, title }) => (
        <NavLink key={path} to={`/${path}`}>
          {title}
        </NavLink>
      ))}
      {accounts.length > 0 && session === null && (
        <NavLink className="compte" to="/auth/connexion">
          {t("Se connecter")}
        </NavLink>
      )}
      {session && <Deconnexion />}
    </nav>
  );
}

function Deconnexion() {
  const queries = useQueryClient();
  const navigate = useNavigate();
  const leave = useMutation({
    mutationFn: signOut,
    onSuccess: async () => {
      await navigate("/");
      // Rien de ce que cette personne a lu ne doit rester en mémoire.
      await queries.resetQueries();
      refreshLanguage();
    },
  });
  return (
    <Bouton
      className="compte"
      genre="discret"
      type="button"
      enCours={leave.isPending}
      onClick={() => leave.mutate()}
    >
      {leave.isError ? t("Réessayer de se déconnecter") : t("Se déconnecter")}
    </Bouton>
  );
}
