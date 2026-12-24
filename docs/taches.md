# Tâches de fond

Une tâche est un travail fait en dehors d'une demande : préparer un export, relancer un client, faire un bilan chaque nuit. La personne reçoit sa réponse sans attendre. Voir la [décision](adr/025-taches.md).

Les tâches fonctionnent avec chaque architecture. Le module doit avoir une base. Pour qu'un autre module réagisse à un fait, voir les [événements](evenements.md).

## Décrire

La tâche et ce qui la fait se placent avec les cas d'usage : `application/` en hexagonal, `services/` en N-tiers.

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifierProduit {
    pub produit_id: i64,
}

impl Job for VerifierProduit {
    const NAME: &'static str = "catalogue.verifier_produit";
}

#[async_trait]
impl Worker<VerifierProduit> for Verification {
    async fn run(&self, job: VerifierProduit, attempt: Attempt) -> imbolo_runtime::Result<()> { ... }
}
```

`Job`, `Worker`, `Attempt` et `Schedule` viennent de `imbolo_runtime::job`. Le module a besoin de `serde` et de `async-trait`, déjà présents avec une ressource.

## Confier

Le stockage confie la tâche dans la transaction qui écrit la donnée. Si la transaction est annulée, la tâche n'existe pas :

```rust
let transaction = self.database.begin().await.map_err(failed)?;
let saved = row(content).insert(&transaction).await.map_err(failed)?;
imbolo_data::tasks::add(&transaction, &VerifierProduit { produit_id: saved.id }).await?;
transaction.commit().await.map_err(failed)?;
```

`imbolo_data::tasks::add_at` prend en plus le moment à partir duquel la faire.

## Faire et planifier

`build` rend les tâches dans le champ `tasks` de `Module` :

```rust
pub struct Module {
    pub routes: Routes,
    pub tasks: Tasks,
}

tasks: Tasks::new(database)
    .on::<VerifierProduit>(verification.clone())
    .planned(Schedule::daily(3, 0).zone("Europe/Paris"), &Bilan, verification),
```

Lancer ensuite `fw generate wiring`, puis `fw migrate` pour créer les tables.

| Planification | Départ |
|---|---|
| `Schedule::every_minutes(15)` | À 0, 15, 30 et 45 |
| `Schedule::daily(3, 0)` | Chaque jour à 3 h |
| `Schedule::weekly(Weekday::Monday, 8, 0)` | Chaque lundi à 8 h |

L'heure est en UTC sans `zone`. Une heure ou un fuseau inconnu arrête le démarrage avec une explication.

## Reprises

| Résultat | Suite |
|---|---|
| Succès | La tâche est retirée de la base |
| Erreur `Unavailable` | Nouvel essai après 1 seconde, puis 2, 4, jusqu'à 5 minutes, sans limite de nombre |
| Autre erreur ou panique | Mêmes délais, puis mise de côté au dixième échec, avec une ligne dans le journal |
| Processus arrêté | Un autre processus, ou le même après son redémarrage, la reprend en une minute environ |

Après correction, les tâches mises de côté se relancent dans la base du module :

```sql
UPDATE fw_tasks SET failed = FALSE, attempts = 0, refusals = 0, next_attempt = 0 WHERE failed;
```

## Tester

`Worker` se teste comme un cas d'usage, sans base. Pour tester aussi l'enregistrement, `Tasks::run_due(moment)` fait les tâches arrivées à échéance à ce moment et attend leur fin.

## À savoir

1. Une tâche peut être faite deux fois si le processus s'arrête au mauvais moment. Un second essai doit donner le même résultat. `attempt.id` reste le même d'un essai à l'autre. Il n'est unique que dans sa base : auprès d'un service extérieur, y joindre le nom de la tâche et celui de l'environnement.
2. Le contenu attend en clair dans la base : y mettre un identifiant, jamais un mot de passe ni un jeton. Il est limité à 65 535 octets.
3. L'ordre des tâches n'est pas garanti. Un module en fait quatre à la fois par processus.
4. Une tâche ajoutée sans `on` ni `planned` pour la faire reste dans la base.
5. Le nom d'une tâche commence par celui du module et ne change pas : des tâches peuvent attendre.
6. Une tâche a une seule planification. Pour deux heures par jour, écrire deux types de tâche.
7. Après un arrêt, une tâche planifiée part une seule fois, même si plusieurs moments sont passés. Elle ne part pas si la précédente n'est pas terminée.
8. Une tâche garde une réservation, pas une transaction. Un calcul long se place dans `tokio::task::spawn_blocking` pour ne pas ralentir les demandes.
