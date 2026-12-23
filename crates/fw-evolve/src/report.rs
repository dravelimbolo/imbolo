//! Présentation d'un plan au développeur.

use std::fmt;

use fw_arch::SharedTransaction;

use crate::{Decision, Plan, RemoteCall, Request};

impl fmt::Display for Plan {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(out, "Évolution : {}\n\nFichiers", self.request.title())?;
        for (path, action) in self.files() {
            writeln!(out, "  {action:<10} {}", path.display())?;
        }
        match &self.request {
            Request::Extract { module, .. } => self.write_extraction(out, module),
            Request::Modularize => write_correction(
                out,
                "Un module ne pourra plus utiliser un autre module que par son contrat.",
            ),
            Request::Hexagonal => write_correction(
                out,
                "Les fichiers changent de dossier : les branches en cours devront être rebasées.",
            ),
        }
    }
}

impl Plan {
    fn write_extraction(&self, out: &mut fmt::Formatter<'_>, module: &str) -> fmt::Result {
        writeln!(
            out,
            "  Le code de app, modules et contracts reste inchangé.\n\nDonnées\n  Aucune copie. Les données gardées en mémoire ne sont pas transférées.\n\nRisques\n  Les URL /{module} passent par un relais vers le service."
        )?;
        for RemoteCall {
            caller,
            provider,
            operation,
        } in &self.remote_calls
        {
            writeln!(
                out,
                "  {caller} -> {provider}.{operation} devient un appel réseau."
            )?;
        }
        for decision in &self.decisions {
            write_decision(out, decision)?;
        }
        Ok(())
    }
}

fn write_correction(out: &mut fmt::Formatter<'_>, risk: &str) -> fmt::Result {
    writeln!(
        out,
        "  Le corps des fonctions garde le même texte, sauf les chemins à corriger.\n\nDonnées\n  Aucun changement.\n\nRisques\n  {risk}"
    )
}

fn write_decision(out: &mut fmt::Formatter<'_>, decision: &Decision) -> fmt::Result {
    let SharedTransaction {
        name,
        owner,
        modules,
        file,
        line,
    } = &decision.transaction;
    writeln!(
        out,
        "\nTransaction coupée : {name} ({}:{line})",
        file.display()
    )?;
    writeln!(out, "  Modules : {owner}, {}", modules.join(", "))?;
    if decision.strategy.is_some() {
        return writeln!(
            out,
            "  Décision : saga, étapes idempotentes annulées par compensation."
        );
    }
    writeln!(out, "  Décision attendue :")?;
    writeln!(
        out,
        "    saga         étapes compensées, avec clés d'idempotence. Disponible."
    )?;
    writeln!(
        out,
        "    outbox       messages enregistrés puis livrés. Prévu au jalon J5."
    )?;
    writeln!(
        out,
        "    idempotence  insuffisante seule : elle ne défait pas une étape réussie."
    )?;
    writeln!(out, "  Choisir avec : --decision {name}=saga")
}
