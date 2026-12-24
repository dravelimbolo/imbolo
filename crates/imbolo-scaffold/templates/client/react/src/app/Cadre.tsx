import { useEffect, useRef } from "react";
import { Link, Outlet, ScrollRestoration, useLocation } from "react-router";

import { t } from "../api/language";
import { Alerte } from "../ui";
import { Menu } from "./Menu";
import type { Notice } from "./screen";

/** Cadre de toutes les pages. */
export function Cadre() {
  const main = useRef<HTMLElement>(null);
  const location = useLocation();
  const { pathname } = location;
  const previous = useRef(pathname);
  useEffect(() => {
    // Un lecteur d'écran annonce la nouvelle page, comme après un vrai chargement.
    if (previous.current !== pathname) main.current?.focus();
    previous.current = pathname;
  }, [pathname]);
  const notice = (location.state as Notice | null)?.notice;
  return (
    <>
      <a className="evitement" href="#contenu">
        {t("Aller au contenu")}
      </a>
      <header className="barre">
        <div className="barre-contenu">
          <Link className="marque" to="/">
            {{name}}
          </Link>
          <Menu />
        </div>
      </header>
      <main className="contenu" id="contenu" tabIndex={-1} ref={main}>
        {notice && <Alerte genre="succes">{notice}</Alerte>}
        <Outlet />
      </main>
      <ScrollRestoration />
    </>
  );
}
