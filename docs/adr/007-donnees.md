# ADR 007 : Traiter les données séparément du code

Statut : acceptée. Date : 2026-12-23.

## Contexte

Un retour arrière Git ne restaure pas les données.

## Décision

Une évolution de données suit trois étapes : sauvegarde, copie, vérification. Aucune suppression n'est automatique.

## Conséquences

Les écritures faites après une extraction demandent une décision lors d'un retour arrière.
