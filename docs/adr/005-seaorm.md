# ADR 005 : Utiliser SeaORM derrière les repositories

Statut : acceptée. Date : 2026-12-23.

## Contexte

Le même code généré doit fonctionner avec PostgreSQL, MySQL et SQLite.

## Décision

SeaORM est retenu. Il reste limité aux adaptateurs de persistance.

## Conséquences

Le métier ignore l'ORM. SQLx reste accessible pour une requête particulière.
