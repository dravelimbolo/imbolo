import { useMutation, useQueryClient } from "@tanstack/react-query";
import { NavLink, useLocation, useNavigate } from "react-router";

import { refreshLanguage, t } from "../api/language";
import { canAdminister, canOpen, signOut } from "../api/session";
import { accounts, screens } from "../generated/screens";
import { Icone } from "../ui";
import type { Screen } from "./screen";
import { splitMenu } from "./sections";
import { useSession } from "./session";

export function Menu() {
  const { data: session } = useSession();
  const { pathname } = useLocation();
  const links = screens.filter((screen) => canOpen(session, screen));
  if (links.length === 0 && accounts.length === 0) return null;
  const { shown, hidden } = splitMenu(links);
  return (
    <nav className="navigation" aria-label={t("Menu principal")}>
      <div className="rubriques">
        <Rubriques screens={shown} />
        {hidden.length > 0 && (
          // Une nouvelle page referme la liste.
          <details className="plus" key={pathname}>
            <summary>
              {t("Plus")}
              <Icone nom="chevron-down" />
            </summary>
            <div>
              <Rubriques screens={hidden} />
            </div>
          </details>
        )}
      </div>
      <div className="outils">
        {canAdminister(session) && (
          <a
            className="outil"
            href="/administration"
            title={t("Administration")}
          >
            <Icone nom="settings" />
            <span className="lu">{t("Administration")}</span>
          </a>
        )}
        {accounts.length > 0 && session === null && (
          <NavLink to="/auth/connexion">
            <Icone nom="user-round" />
            {t("Se connecter")}
          </NavLink>
        )}
        {session && <Deconnexion />}
      </div>
    </nav>
  );
}

function Rubriques({ screens }: { screens: Screen[] }) {
  return screens.map(({ path, title, icon }) => (
    <NavLink key={path} to={`/${path}`}>
      <Icone nom={icon} />
      {title}
    </NavLink>
  ));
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
  const label = leave.isError
    ? t("Réessayer de se déconnecter")
    : t("Se déconnecter");
  return (
    <button
      className="outil"
      type="button"
      title={label}
      disabled={leave.isPending}
      onClick={() => leave.mutate()}
    >
      <Icone nom="log-out" />
      <span className={leave.isError ? undefined : "lu"}>{label}</span>
    </button>
  );
}
