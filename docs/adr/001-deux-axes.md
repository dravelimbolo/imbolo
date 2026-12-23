# ADR 001 : Deux axes d'architecture indépendants

Statut : acceptée. Date : 2026-12-23.

## Contexte

Le document de vision distingue l'organisation du code et le déploiement, mais les présente dans un même tableau.

## Décision

Le manifeste porte deux champs : `code` (N-tiers ou hexagonal) et `deploiement` (monolithe, modulaire, événementiel, microservices). `fw evolve --to` ne modifie que l'axe concerné.

## Conséquences

Les combinaisons sont explicites. Chaque transition doit être déclarée et testée.
