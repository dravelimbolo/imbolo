# 025. Confier les tâches à la base du module

## Contexte

Certains travaux sont trop longs pour une demande, d'autres partent à une heure donnée. Une tâche gardée en mémoire est perdue à chaque arrêt. La file des événements existe déjà, mais elle demande une architecture événementielle, garde une transaction ouverte pendant l'effet et conserve un reçu pour toujours.

## Décision

1. Une tâche est une ligne de la base du module, écrite dans la même transaction que la donnée.
2. Le processus du module fait ses tâches. Aucun programme de plus n'est nécessaire, et l'extraction d'un module emporte ses tâches avec lui.
3. La description d'une tâche et son traitement ne dépendent pas de la base. Ils se placent avec les cas d'usage.
4. Un processus réserve une tâche pour une minute et prolonge la réservation pendant le travail. S'il la perd, il abandonne son travail et n'écrit plus rien sur cette ligne.
5. Une planification est écrite dans le code, avec des fonctions typées et son fuseau. La base garde seulement le prochain départ.
6. Les règles de reprise sont celles des événements.

```mermaid
flowchart LR
    U["Demande"] --> T["Transaction : donnée et tâche"]
    P["Planification"] --> F[("fw_tasks")]
    T --> F
    F -- "réservation" --> W["Tâche en cours"]
    W -- "succès" --> S["Ligne retirée"]
    W -- "échec" --> F
```

## Règles des planifications

| Situation | Effet |
|---|---|
| Premier démarrage | Rien ne part avant le premier moment prévu |
| Plusieurs moments passés pendant un arrêt | Un seul départ |
| Départ précédent en attente ou en cours | Pas de second départ |
| Planification modifiée dans le code | Prochain départ recalculé au démarrage |
| Heure sautée au changement d'heure | Départ décalé d'autant |
| Heure répétée au changement d'heure | Un seul départ, à la première |

## Conséquences

1. Une tâche est faite au moins une fois : son traitement doit supporter une répétition.
2. La base est interrogée deux fois par seconde et par module qui a des tâches.
3. Pendant un déploiement progressif, l'ancienne version ignore les tâches qu'elle ne connaît pas.

## Alternatives écartées

| Solution | Raison |
|---|---|
| Un courtier ou Redis | Un service de plus à installer, sans transaction commune avec la donnée |
| La syntaxe cron | Une erreur n'apparaît qu'à l'exécution, et le fuseau reste implicite |
| La file des événements | Un effet long y bloquerait les écritures de SQLite |
