# ADR 017 : Partager un module sans format de plugin

Statut : acceptée. Date : 2026-12-23.

## Contexte

Une équipe veut réutiliser ses modules. Un format de plugin demanderait des outils pour le créer, le tester et le publier.

## Décision

1. La source est un projet `fw` ordinaire. Son manifeste décrit déjà la base, les dépendances et les ressources du module.
2. Le code est copié dans le projet. Les règles, l'extraction en service et le déploiement s'y appliquent sans exception.
3. Le module est lu une seule fois, en mémoire. Ce qui est installé est ce qui a été montré.
4. Aucun code du module ne s'exécute avant l'accord.
5. L'installation comprend le contrôle des règles et la compilation. Leur échec remet tous les fichiers dans leur état initial, y compris `Cargo.lock`.

## Conséquences

1. Un module partagé reste lisible, modifiable et contrôlé comme les autres.
2. Une correction faite à la source est à reprendre à la main.
3. Aucun catalogue de modules n'est fourni : une adresse Git suffit.
