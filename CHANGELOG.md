# Journal des modifications

Ce projet suit le versionnement sémantique.

## Non publié

### Ajouté

1. Page de bienvenue des projets neufs, pour les pages du serveur et les clients React, Vue et Angular, avec les choix du projet et des commandes à copier.
2. Symbole d'Imbolo comme icône d'un projet neuf, en vert clair dans les onglets sombres.
3. Pages de la boutique témoin : catalogue, fiche, commande, reçu et refus.
4. Titres, descriptions et présentation des modules dans Swagger, avec le nom et la version du projet.
5. Adresses `/docs` et `/health`, en plus de `/documentation` et `/sante`.
6. Neuf types de champs : `longtext`, `email`, `url`, `phone`, `color`, `slug`, `choice`, `decimal` et `time`.
7. Attributs de champs : `unique`, `index`, `min`, `max`, `scale` et `default`, et l'option `--hint`.
8. Relations un à un, avec un lien `unique`, et plusieurs à plusieurs, avec un lien `many`.
9. Règles de champs réutilisables dans `imbolo_runtime::rule`, et nombres exacts dans `imbolo_runtime::decimal`.
10. Composants `Zone`, `ListeDeroulante` et `Cases`, dans les pages du serveur et les trois clients.
11. Présentations d'une valeur dans une page : `money`, `number`, `long_date`, `ago` et `excerpt`, selon la langue.
12. `fw superuser` crée un administrateur, ou rend administrateur un compte existant.
13. Un administrateur crée les comptes, par l'API ou par une page.
14. Groupes et droits : `Access::Permission`, quatre droits par ressource, droits propres à un compte.
15. Comptes, groupes et droits dans l'espace d'administration, avec recherche et pages. L'API de ces deux listes accepte `page`, `size` et `search`, et annonce son total.
16. En-têtes CORS pour les sites de `FW_TRUSTED_ORIGINS`, qui peuvent maintenant lire les réponses.
17. Thème `riviere`, sombre, appliqué par défaut aux pages et aux clients d'un projet neuf. `neutre` reste disponible.
18. Espace d'administration sur `/administration`, avec `fw add admin` : listes, recherche, filtres, pagination, formulaires, fichiers et sa propre page de connexion.
19. Dans l'administration, `alert` fait ressortir les valeurs d'un choix qui attendent une action.
20. Page `/{id}/fiche` pour chaque élément, grille d'images pour une ressource avec un fichier, et numéros de page dans les listes.
21. Composants `icone`, `image` et `pagination`, dans les deux syntaxes de gabarits.
22. Dessins choisis d'après le nom d'une rubrique ou d'un élément, et tuiles pour les listes courtes, dans les pages et l'administration.
23. Bouton pour afficher un mot de passe et six cases pour un code à 6 chiffres, dans les pages et les trois clients.
24. Fiche, grille d'images, tuiles, dessins, numéros de page et menu à cinq rubriques dans les clients React, Vue et Angular.
25. Ressource en lecture seule dans l'administration, quand le code garde seulement la règle `READ`, et règle `Access::Nobody`.
26. Boutique témoin complète : base de données, catégories, étiquettes, images, comptes, administration et commandes qui réservent le stock.
27. Suppression d'un compte par un administrateur, dans l'API et dans l'administration.
28. Suppression de plusieurs éléments dans l'administration, avec confirmation et raison de chaque refus.
29. Modification de plusieurs éléments dans l'administration, pour un champ à choix ou un oui ou non.
30. Journal des créations, modifications et suppressions de chaque personne connectée, depuis l'administration, les pages, les clients ou l'API : historique d'un élément, liste complète pour l'administrateur et derniers éléments à reprendre sur l'accueil. `fw migrate` crée sa table, et `journal` choisit la durée de conservation.
31. Un module peut garder ses données dans MongoDB : `fw generate resource … --database mongodb`. La même option choisit une autre base SQL pour un module.

### Modifié

1. L'API est servie sous `/api/v1`. Les pages gardent leur adresse.
2. Six noms de module sont réservés, dont `api`, `docs` et `health`.
3. `fw generate resource` affiche l'adresse complète de l'API.
4. Une ressource neuve demande un droit pour chaque action, lecture comprise. Le rôle `admin` les a tous. Une ressource déjà créée garde ses règles.
5. Le menu montre seulement les écrans que la personne peut lire.
6. `fw new` crée un projet avec ses pages, ses comptes et son administration. `--interface aucun` garde l'ancien comportement, et `--no-auth` retire les comptes.
7. Le menu des pages montre cinq rubriques avec leur dessin. L'administration, le compte et la déconnexion deviennent des icônes.
8. Sur un téléphone, une ligne de tableau devient un bloc au lieu de défiler sur le côté.

Pour proposer les droits dans un projet existant, ajouter `mod permissions;` et `permissions: permissions::ALL,` dans les réglages de `modules/auth/src/lib.rs`, puis lancer `fw generate wiring` et `fw migrate`.

### Corrigé

1. La documentation de `POST /notifications` annonçait 200 au lieu de 202.
2. Un client refusait une date obligatoire avec un libellé.
3. Une commande entre plusieurs modules est annulée si la personne coupe la connexion au milieu.
4. Une page démesurée de la liste des comptes est vide, au lieu d'échouer.
5. `fw check` échouait avec un tableau de bord et aucune ressource.
6. `fw check` refusait une ressource de plus de onze champs : une correspondance simple compte maintenant une fois.
7. `fw check` refusait un module de plus de cinq ressources avec pages : chacune a maintenant sa fonction dans `resources.rs`.
8. Le client Vue arrondissait le texte d'une saisie de nombre.

### Sécurité

1. Un formulaire de plusieurs milliers de champs n'occupe plus le serveur : il est refusé au-delà de 2 000.
2. Avec MySQL, un lien de mot de passe oublié ne vaut plus pour une adresse voisine, comme `ß` et `ss`.
3. Les codes faux de double authentification sont comptés par compte, toutes adresses confondues.
4. Relier ou retirer un fournisseur externe demande le mot de passe et le code.
5. Une connexion commencée avec un ancien mot de passe n'ouvre plus de session après son changement.
6. Activer la double authentification ferme les autres sessions.
7. Les inscriptions et les départs vers un fournisseur sont limités par adresse, et un afflux de mots de passe est refusé au lieu de faire attendre.
8. L'adresse du premier administrateur ne peut plus être prise avant lui.
9. Une adresse électronique qui en contient une autre est refusée.
10. Une requête relayée ne peut plus sortir des adresses de son module.
11. `fw add module` refuse les tables inconnues de `Cargo.toml` et signale les adresses ouvertes à tous.
12. `fw` n'écrit plus à travers un lien symbolique du projet.
13. Un caractère nul est refusé dans toutes les saisies.
14. Les réponses de l'API ne sont gardées par aucun cache.
15. Les migrations et la création des certificats ne reçoivent plus les secrets de l'application.
16. Les demandes en cours sont bornées, au total et par client, et les connexions par adresse.
17. Une connexion qui n'envoie pas ses en-têtes est fermée après 75 secondes.
18. L'inscription est fermée dans les nouveaux projets. Les écrans ne la proposent plus quand elle l'est.

## 0.1.0, à dater le jour de la publication

Première version publiée.

### Ajouté

1. Workspace Rust et commande `fw` minimale.
2. Contrôles automatiques : format, lint, tests et audit des dépendances.
3. Décisions d'architecture et guide de contribution.
4. Lecture et validation du manifeste `fw.toml`.
5. Briques communes `imbolo-runtime` et application témoin à deux modules.
6. Commande `fw check` pour les règles d'architecture.
7. Suivi des fichiers générés, sans écrasement du code manuel.
8. Commande `fw generate wiring` : câblage produit à partir du manifeste et des contrats.
9. Simulation d'une extraction avec `fw evolve --plan`.
10. Extraction d'un module avec `fw evolve --apply`, validée par les mêmes tests avant et après.
11. Retour arrière avec `fw evolve rollback`, sans perte du travail ajouté.
12. Option `fw check --tests`, qui lance tous les processus puis les tests.
13. Création d'un projet avec `fw new`, en mode interactif ou non.
14. Bases SQLite, PostgreSQL et MySQL par module, avec `fw migrate`.
15. CRUD complet par couche avec `fw generate resource`, testé sur les trois bases.
16. `fw check` complet : format, lint, architecture, limites, audit et tests.
17. Diagnostic du projet et de l'environnement avec `fw doctor`.
18. Serveur de développement avec rechargement : `fw serve`.
19. Script de renommage du framework.
20. Protections HTTP actives par défaut : limites, en-têtes, débit et journal.
21. Règle d'accès obligatoire pour chaque URL, avec refus par défaut.
22. Protection contre les requêtes d'autres sites.
23. Comptes, sessions et rôles avec `fw add auth`.
24. Ressources protégées par défaut, y compris après extraction en service.
25. Requêtes JSON ou formulaires, avec toutes les erreurs rattachées à leur champ.
26. Documentation OpenAPI et interface Swagger, réunies après extraction.
27. Double authentification par code à usage unique, avec codes de secours.
28. Inventaire des dépendances au format CycloneDX avec `fw sbom`.
29. Connexion par Google, GitLab, GitHub ou un autre fournisseur OpenID Connect.
30. Image et démarrage en production générés dans `deploiement`, mis à jour après chaque évolution.
31. Organisation N-tiers : ressources, câblage et règles propres, avec la même API qu'en hexagonal.
32. `fw explain` présente chaque architecture et ses évolutions.
33. `fw new` recommande une architecture selon l'équipe, le métier et la charge.
34. Dans un monolithe, un module garde son contrat et les autres l'utilisent directement.
35. `fw evolve --to monolithe-modulaire` sépare les contrats des modules sans toucher au corps du code.
36. `fw evolve --to hexagonal` fait passer un code N-tiers en hexagonal, avec la même API.
37. `fw evolve` replace un service dans l'application.
38. Les transactions restées locales gardent leur isolation après une extraction.
39. Un module réagit aux événements d'un autre, livrés depuis la base sans perte ni double effet.
40. Le déploiement `evenementiel` est disponible dans `fw new` et `fw evolve`.
41. Les événements sont livrés entre deux services, avec les mêmes garanties que dans un seul processus.
42. Les processus échangent en TLS mutuel, avec un certificat par processus et des appelants limités à ceux de `fw.toml`.
43. Une route peut servir une page ou un formulaire HTML, avec saisie conservée, erreurs par champ et retour à la connexion.
44. `fw new --interface serveur` crée des pages rendues par le serveur, sans JavaScript.
45. Thème neutre clair et sombre, composants et contrastes contrôlés par un test.
46. `fw add auth` ajoute les pages d'inscription, de connexion et de compte aux projets qui ont une interface.
47. `fw generate resource` crée les écrans d'une ressource : liste, formulaires et suppression.
48. `fw add dashboard` réunit les ressources dans une page, qui reste disponible quand un service est arrêté.
49. `fw add mail` envoie des messages, confirme les adresses et permet de remplacer un mot de passe oublié.
50. `fw add websocket` prévient les personnes connectées. Les droits sont vérifiés avant l'ouverture et pendant toute la connexion.
51. Client React séparé avec `--interface react` ou `fw add react`, relié à l'API par des types produits depuis OpenAPI.
52. Client Vue séparé avec les mêmes écrans, composants et tests que React.
53. Client Angular séparé avec les mêmes écrans, composants et tests.
54. Thèmes `registre` et `galet`, choisis avec `--theme` ou changés avec `fw theme` sans toucher aux écrans.
55. Thème `bootstrap`, pour les pages du serveur et les trois clients.
56. Thème `material`, avec MUI, Vuetify ou Angular Material selon le client.
57. Thème `tailwind`, dont les classes suivent `tokens.css` dans les trois clients.
58. `fw add module`, qui montre puis installe un module pris dans un autre projet, et remet tout en état après un échec.
59. Images du thème Bootstrap rétablies si `fw theme` échoue.
60. `fw serve` refuse un port occupé, au lieu d'annoncer comme prête l'application d'un autre projet.
61. Tests fournis avec une ressource : ils réussissent aussi avec le thème Bootstrap.
62. Pages du serveur à la syntaxe de Vue avec `fw new --gabarits vue`, traduites et vérifiées pendant la compilation.
63. Gabarits à la syntaxe de Vue : `===`, `.length` et `a ? b : c` acceptés, et ligne du gabarit donnée pour un nom inconnu.
64. Champs `date` et `datetime` dans les ressources, enregistrés en UTC et affichés dans le fuseau `interface.fuseau`.
65. Erreurs traduites dans les langues du réglage `langues`, avec les messages d'Imbolo fournis en anglais.
66. Pages du serveur traduites, avec les textes d'Imbolo fournis en anglais, et contrôle des traductions manquantes dans `fw check`.
67. Écrans des clients Angular, React et Vue traduits, thèmes compris, avec les mêmes fichiers que le serveur.
68. Langue et fuseau choisis par chaque personne, gardés dans son compte, et courriels écrits dans sa langue.
69. Liens entre ressources d'un module avec `categorie:Categorie` : clé étrangère, contrôles, noms affichés et liste de choix dans les pages du serveur.
70. Liste de choix et nom de l'élément lié dans les clients Angular, React et Vue, avec chaque thème.
71. Recherche, ordre et filtres des listes, dans l'API et les pages du serveur.
72. Recherche, ordre et filtres dans les écrans des clients Angular, React et Vue, avec chaque thème.
73. Tâches de fond et tâches planifiées, enregistrées avec les données, reprises après un échec ou un arrêt, avec chaque architecture.
74. Fichiers joints avec `photo:file?`, dans l'API et les pages du serveur : contenu dans la base, type vérifié et limite de taille propre.
75. Fichiers joints dans les clients React, Vue et Angular : envoi, aperçu, remplacement et retrait.
76. Mesures des demandes au format de Prometheus, sur une adresse à part et fermée par défaut.
77. Cache en mémoire pour les services, `imbolo_runtime::cache`, avec une taille et une durée obligatoires.
78. Exemples d'un module avec `fw generate demo`, ajoutés dans des tables vides par `fw demo`.
79. `fw check` ne refuse plus un grand projet dont les tests dépassaient la limite de débit.
80. Connexions chiffrées à PostgreSQL et MySQL, dès que le serveur les propose. Un serveur MySQL 8.4 neuf est accepté.
81. `fw check` accepte un projet qui réunit toutes les fonctions, et une ressource publique avec des pages. Limite de connexions par adresse réglable avec `FW_LOGIN_LIMIT`.
82. Clients sans demande inutile en 404 : icône de l'onglet, comptes absents, élément supprimé. Champ de recherche assez large avec chaque thème.
83. Option `--label` de `fw generate resource` : libellés avec accents dans les pages, les clients et la documentation de l'API.
84. Installation avec `cargo install imbolo`. Le projet créé dépend de la version publiée, et les crates s'appellent `imbolo-…`.
85. Logo d'Imbolo dans `docs/images`, pour fond clair et fond sombre.
