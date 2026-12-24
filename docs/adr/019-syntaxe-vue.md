# ADR 019 : Traduire la syntaxe de Vue pour Askama

Statut : acceptée. Date : 2026-12-23. Complète l'[ADR 018](018-gabarits-vue-inertia.md).

## Contexte

Une personne qui connaît Vue doit apprendre une autre syntaxe pour écrire les pages du serveur. Les outils existants ne vérifient pas les variables, et l'un d'eux laisse passer du code malveillant.

## Décision

1. La crate `imbolo-template` traduit un gabarit `.vue.html` en gabarit Askama pendant la compilation. Askama garde la vérification des variables et la protection du HTML.
2. La traduction est faite par une macro. Aucun fichier intermédiaire ne peut donc être périmé.
3. Les composants portent les noms et les propriétés de ceux du client Vue.
4. Ce qui n'est pas traduit est refusé, avec la ligne et la colonne. Rien n'est ignoré en silence, sauf `:key`, sans utilité dans une page du serveur.
5. Ce qui contournerait la protection est refusé : `v-html`, les filtres, la syntaxe d'Askama, les scripts et les styles placés dans le HTML.
6. Askama reste le choix par défaut.

## Conséquences

1. Les expressions suivent les règles d'Askama, pas celles de JavaScript. Les valeurs facultatives se préparent en Rust.
2. Les deux syntaxes peuvent coexister dans un projet. Un module garde celle avec laquelle il a été créé.
3. Le cadre des pages, l'erreur, les comptes et le tableau de bord restent écrits avec Askama.
4. Ce traducteur est à entretenir par le projet.
