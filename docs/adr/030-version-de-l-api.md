# 030. Servir l'API sous /api/v1

## Contexte

L'API et les pages du serveur partageaient les mêmes adresses. Un client mobile installé ne se met pas à jour en même temps que le serveur : il lui faut une adresse dont le comportement ne change pas.

## Décision

1. L'API est servie sous `/api/v1`. Le préfixe est posé une fois, quand les routes sont assemblées. Aucun module ne l'écrit.
2. Les pages, les fichiers publics et les connexions WebSocket gardent leur adresse. Une personne ou un navigateur les ouvre, et l'application les change en même temps que le code qui s'en sert.
3. Les deux adresses de connexion par un fournisseur externe ne portent pas de version. La seconde est enregistrée chez le fournisseur.
4. Dans OpenAPI, la version est dans `servers`, pas dans chaque chemin. Les noms des opérations et les types des clients restent les mêmes d'une version à l'autre.
5. La sonde est hors version. `/health` est le nom habituel des outils, `/sante` reste valable.
6. Aucune redirection depuis les anciennes adresses : rien n'était publié.
7. `api`, `app`, `docs`, `documentation`, `health` et `sante` ne peuvent plus nommer un module.

## Conséquences

1. Après une extraction, l'application relaie deux adresses par service : son API et ses pages.
2. Le menu des versions de Swagger est prêt à en recevoir une seconde.
3. Une version 2 demandera de choisir, route par route, ce qui change. Le framework ne sait pas encore servir deux versions d'une même URL.

## Alternatives écartées

| Solution | Raison |
|---|---|
| Un en-tête `Accept` avec la version | Impossible à ouvrir dans un navigateur, facile à oublier |
| Un paramètre `?version=1` | Se perd dans les liens, et une demande sans lui reste ambiguë |
| Une version par module | Plusieurs numéros à suivre pour un seul client |
| Le préfixe écrit par chaque module | Un oubli ne se verrait qu'en production |
