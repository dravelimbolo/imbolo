# 029. Remplir les tables par le code du module

## Contexte

Un projet neuf a des écrans vides. Des données d'exemple aident à le montrer, mais elles ne doivent ni contourner les règles du métier, ni arriver dans une base de production.

## Décision

1. `fw generate demo <module>` écrit une fois `src/demo.rs` dans le module. Le fichier appartient ensuite au développeur.
2. Sa fonction `create` passe par les services. Les liens, les contrôles, les événements et les trois bases suivent donc le même chemin que l'application.
3. Le programme de migration l'appelle, seulement pour `fw demo`, qui demande une confirmation. L'application ne la contient dans aucun de ses chemins de démarrage.
4. Un module qui a des migrations en attente est refusé, et un module qui contient déjà des données ne reçoit rien.

## Conséquences

1. Un changement du modèle qui oublie les exemples ne compile plus : ils ne vieillissent pas en silence.
2. Les exemples suivent le module quand son code change d'organisation ou devient un service.
3. Les services ouvrent leurs propres transactions : un refus au milieu laisse les exemples précédents.

## Alternatives écartées

| Solution | Raison |
|---|---|
| Un fichier SQL | Différent pour chaque base, et sans les règles du métier |
| Un fichier JSON ou TOML | Un format de plus, avec les liens et les dates à interpréter |
| Des valeurs tirées au hasard | Un résultat différent à chaque lancement, et une dépendance |
| Remplir au premier démarrage | Risque d'exemples en production |
