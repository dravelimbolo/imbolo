# ADR 006 : Exécuter une évolution sur une branche dédiée

Statut : acceptée. Date : 2026-12-23.

## Contexte

Une transformation peut échouer ou être refusée.

## Décision

L'arbre Git doit être propre. L'évolution se déroule sur une branche dédiée, puis est validée par les mêmes tests qu'avant.

## Conséquences

Un échec ramène à l'état initial. Un dépôt Git est nécessaire.
