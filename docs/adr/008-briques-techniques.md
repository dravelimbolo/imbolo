# ADR 008 : Choisir des briques Rust éprouvées

Statut : acceptée. Date : 2026-12-23.

## Contexte

Le framework ne doit pas réécrire les fondations existantes.

## Décision

Tokio, Axum et Tower pour HTTP, clap pour la CLI, tracing pour les journaux, utoipa pour OpenAPI, Askama pour les templates.

## Conséquences

Chaque brique est ajoutée au moment où elle sert. Le choix entre rendu serveur et client séparé est reporté au jalon J6.
