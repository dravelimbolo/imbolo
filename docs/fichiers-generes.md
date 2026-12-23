# Fichiers générés

L'outil enregistre l'empreinte SHA-256 de chaque fichier qu'il écrit dans `.fw/generated.toml`. Ce registre se versionne avec le projet.

| Situation | Comportement |
|---|---|
| Fichier absent | Création |
| Fichier généré intact | Mise à jour ou suppression |
| Fichier généré puis modifié | Refus |
| Fichier écrit à la main | Refus |

Un seul refus arrête toute l'opération avant la première écriture. La liste complète des fichiers concernés est affichée.

Un fichier généré ne se modifie pas : le comportement s'étend dans les modules. Pour abandonner une modification, restaurer le fichier avec `git restore <fichier>`.
