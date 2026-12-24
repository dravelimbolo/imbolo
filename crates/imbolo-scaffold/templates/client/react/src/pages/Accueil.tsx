import { useRef } from "react";

import { t } from "../api/language";
import { project } from "../generated/project";
import { Copie } from "./Copie";
import { line, type Step, steps } from "./steps";

const FILE = "client/src/pages/Accueil.tsx";

/** Page de bienvenue, à remplacer par la vôtre. */
export function Accueil() {
  return (
    <div className="bienvenue">
      <title>{`${t("Bienvenue dans Imbolo")} | ${project.name}`}</title>
      <Entete />
      <div className="depart">
        <div className="accueil">
          <h1>
            {t("Bienvenue dans")} <span>Imbolo</span>
          </h1>
          <p className="confirmation">
            <span className="icone icone-succes" />
            <span>
              {t("Votre application")} <strong>{project.name}</strong>{" "}
              {t("fonctionne.")}
            </span>
          </p>
        </div>
        <div className="illustration">
          <div className="sceau">
            <div
              className="caiman"
              role="img"
              aria-label={t("Le caïman à facettes d'Imbolo se mord la queue.")}
            />
          </div>
        </div>
        <div className="vallee" />
      </div>
      <section className="etapes" aria-labelledby="titre-etapes">
        <h2 id="titre-etapes">{t("Prochaines étapes")}</h2>
        <ol role="list">
          {steps.map((step) => (
            <Etape key={step.command} step={step} />
          ))}
        </ol>
      </section>
      <Projet />
      <Fichier />
    </div>
  );
}

function Entete() {
  return (
    <div className="tete">
      <div className="enseigne">
        <span className="logotype" role="img" aria-label="Imbolo" />
        <span className="version">{project.version}</span>
      </div>
      <nav className="liens" aria-label={t("Ressources d'Imbolo")}>
        <a href="https://github.com/dravelimbolo/imbolo/blob/main/docs/README.md">
          <span className="icone icone-documentation" />
          {t("Documentation")}
        </a>
        <a href="https://github.com/dravelimbolo/imbolo">
          <span className="icone icone-code" />
          {t("Code source")}
        </a>
      </nav>
    </div>
  );
}

function Etape({ step }: { step: Step }) {
  const code = useRef<HTMLElement>(null);
  const text = line(step);
  return (
    <li>
      <span>{step.title}</span>
      <code ref={code}>
        {step.command}
        {step.option && (
          <>
            {" "}
            <span className="parametre">{step.option}</span>
          </>
        )}
      </code>
      <Copie
        text={text}
        name={t("Copier la commande {commande}", { commande: text })}
        done={t("Commande copiée.")}
        source={code}
      />
    </li>
  );
}

function Projet() {
  return (
    <section className="projet" aria-labelledby="titre-projet">
      <h2 id="titre-projet">{t("Votre projet")}</h2>
      <dl>
        <div>
          <dt>{t("Architecture")}</dt>
          <dd>{t(project.deployment)}</dd>
        </div>
        <div>
          <dt>{t("Code")}</dt>
          <dd>{t(project.code)}</dd>
        </div>
        <div>
          <dt>{t("Base de données")}</dt>
          <dd>{t(project.database)}</dd>
        </div>
      </dl>
    </section>
  );
}

function Fichier() {
  const code = useRef<HTMLElement>(null);
  return (
    <section className="fichier" aria-labelledby="titre-fichier">
      <h2 id="titre-fichier">
        <span className="icone icone-fichier" />
        {t("Modifier cette page")}
      </h2>
      <code ref={code}>{FILE}</code>
      <Copie
        text={FILE}
        name={t("Copier le chemin du fichier")}
        done={t("Chemin copié.")}
        source={code}
      />
    </section>
  );
}
