# ADR 002 : Séparer le code généré du code manuel

Statut : acceptée. Date : 2026-12-23.

## Contexte

Une évolution ne doit jamais écraser le travail du développeur.

## Décision

Le code généré et le code manuel vivent dans des fichiers distincts. L'empreinte de chaque fichier généré est enregistrée. Une empreinte différente arrête l'outil avant toute écriture.

## Conséquences

Le développeur doit étendre le code par les points prévus. Un fichier généré modifié demande une décision.
