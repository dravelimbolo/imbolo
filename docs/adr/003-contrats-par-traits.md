# ADR 003 : Relier les modules par des traits

Statut : acceptée. Date : 2026-12-23.

## Contexte

Une extraction ne doit changer que le câblage.

## Décision

Un module dépend d'un trait, jamais du type concret d'un autre module. Les adaptateurs sont injectés au démarrage.

## Conséquences

Un appel local peut devenir un appel réseau. Les contrats sont donc asynchrones et renvoient des erreurs explicites.
