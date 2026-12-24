# ADR 004 : Rendre explicites les transactions entre modules

Statut : acceptée. Date : 2026-12-23.

## Contexte

Une transaction commune ne survit pas à une séparation en services.

## Décision

Une transaction entre modules passe par une API unique et visible. `fw check` refuse les autres formes.

## Conséquences

`fw evolve --plan` peut la détecter et proposer outbox, saga ou idempotence. L'application est refusée sans décision.
