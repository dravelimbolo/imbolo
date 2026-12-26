# 033. Garder un module dans MongoDB

Statut : acceptée

## Contexte

Certaines données se rangent mieux en documents : des mesures, des journaux, des fiches dont les champs varient. Les repositories cachaient déjà la base au service, mais `fw` ne savait produire que du SQL.

## Décision

1. La base se choisit par module, et un module n'en a qu'une. Un projet garde donc ses comptes en SQL à côté d'un module dans MongoDB.
2. Le stockage emploie le pilote officiel, derrière `imbolo_data::mongo`. Aucune couche commune ne prétend cacher les deux familles de bases.
3. L'identifiant reste un entier, donné par un compteur. Les adresses, les pages, les clients et l'administration ne changent pas.
4. Le pilote est une fonctionnalité optionnelle : un projet en SQL ne le compile pas.
5. Les liens, les fichiers, les événements et les tâches reposent sur des transactions et des clés étrangères. Ils sont refusés avec une explication, au lieu d'offrir moins de garanties sans le dire.

```mermaid
flowchart LR
    F["fw.toml<br>base du module"] --> G["fw generate<br>resource"]
    G --> S["Stockage SQL"]
    G --> M["Stockage MongoDB"]
    S --> T["Même trait,<br>mêmes tests"]
    M --> T
```

## Conséquences

1. Les tests produits pour une ressource passent sans changement sur les deux familles de bases.
2. Ajouter un élément demande deux écritures : le compteur, puis le document. Un numéro peut donc manquer après un échec.
3. Passer un module existant de SQL à MongoDB reste un travail à la main : le stockage et les données changent.
