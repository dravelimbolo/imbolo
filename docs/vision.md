# Imbolo : framework Rust multi-architecture évolutif

> Document de vision et de conception, version 0.1. La commande est `fw`. Imbolo est le nom du framework et pourra changer.

## Sommaire

1. Vision
2. Parcours du développeur
3. Choix de l'architecture
4. Le principe qui rend l'évolution possible
5. Évoluer ou basculer en une commande
6. Fonctionnalités intégrées
7. Frontend
8. Sécurité
9. Qualité et conventions
10. Briques techniques
11. Feuille de route
12. Risques et décisions ouvertes

---

## 1. Vision

Un framework Rust aussi complet que Django, où le développeur :

1. **choisit** son architecture dès la création du projet ;
2. **comprend** ce choix : chaque option est expliquée avec ses enjeux et ses possibilités d'évolution ;
3. **évolue ou bascule** vers une autre architecture en une commande, sans perdre son travail ;
4. **reçoit** un code, des générateurs et des règles adaptés à l'architecture choisie.

**Promesse : commencer simple, grandir sans réécrire.**

---

## 2. Parcours du développeur

```mermaid
flowchart TD
    A["fw new mon-projet"] --> B["Questions : équipe, domaine, charge, délais"]
    B --> C["Recommandation expliquée"]
    C --> D{"Le développeur choisit"}
    D --> E["Génération du projet adapté"]
    E --> F["Développement : fw generate"]
    F --> G["Vérification : fw check"]
    G --> H{"Le besoin change ?"}
    H -- non --> F
    H -- oui --> I["fw evolve"]
    I --> F
```

L'assistant recommande, le développeur décide. Exemple :

```text
$ fw new boutique
? Taille de l'équipe          2 à 5
? Complexité métier           moyenne
? Charge attendue             modérée

Recommandé : monolithe modulaire + hexagonal
  Avantages   : un seul déploiement, modules isolés, tests faciles
  Contraintes : plus de fichiers qu'en N-tiers
  Évolutions  : microservices, événementiel
```

---

## 3. Choix de l'architecture

Deux choix distincts, qui se combinent :

1. **Organisation du code** : N-tiers ou hexagonal.
2. **Déploiement et communication** : monolithe, monolithe modulaire, microservices, événementiel.

| Architecture | Adaptée quand | Enjeux | Évolue vers |
|---|---|---|---|
| Monolithe N-tiers | Prototype, CRUD, petite équipe | Couplage qui grandit vite | Modulaire, hexagonal |
| Monolithe modulaire | Produit qui va durer | Discipline sur les frontières | Microservices, événementiel |
| Hexagonal | Métier riche, tests exigeants | Plus d'abstractions | Tous les déploiements |
| Événementiel | Traitements asynchrones, découplage | Cohérence différée, débogage | Microservices |
| Microservices | Plusieurs équipes, charges inégales | Réseau, données réparties, exploitation | Regroupement en modulaire |

```mermaid
flowchart LR
    N["Monolithe N-tiers"] --> M["Monolithe modulaire"]
    M --> E["Modulaire + événements"]
    M --> S["Microservices"]
    E --> S
    S -. regroupement .-> M
```

D'autres architectures pourront être ajoutées sous forme de **plugins**.

---

## 4. Le principe qui rend l'évolution possible

Le code métier ne dépend jamais de l'architecture technique. Il communique avec l'extérieur par des **contrats** (traits Rust). Changer d'architecture revient à changer les **adaptateurs** et le câblage.

```mermaid
flowchart TB
    subgraph Entrees["Entrées"]
        URL["URL / routes"]
        WS["WebSocket"]
        CLI["CLI et tâches"]
    end
    URL --> CTRL["Contrôleurs"]
    WS --> CTRL
    CLI --> SRV
    CTRL --> SRV["Services : cas d'usage"]
    SRV --> MOD["Modèles métier"]
    SRV --> PORT["Contrats : repository, mail, événements"]
    ADP["Adaptateurs : ORM, SMTP, bus"] -. implémentent .-> PORT
```

### Manifeste du projet

Un fichier unique, `fw.toml`, décrit l'architecture :

```toml
[architecture]
code = "hexagonal"
deploiement = "monolithe-modulaire"

[modules.catalogue]
database = "postgres"

[modules.commandes]
database = "postgres"
depend_de = ["catalogue"]
```

### Structure d'un module (exemple hexagonal)

```text
modules/commandes/
├── domain/          # modèles et règles métier
├── application/     # services et contrats
├── adapters/
│   ├── http/        # contrôleurs et URL
│   └── persistence/ # repositories
└── tests/           # tests et mocks
```

---

## 5. Évoluer ou basculer en une commande

```bash
fw evolve --to microservices --module commandes --plan   # simuler
fw evolve --to microservices --module commandes --apply  # appliquer
fw evolve rollback                                       # revenir en arrière
```

```mermaid
flowchart TD
    A["Analyse du projet"] --> B["Plan : fichiers, données, risques"]
    B --> C{"Validation du développeur"}
    C -- non --> Z["Aucun changement"]
    C -- oui --> D["Branche Git dédiée"]
    D --> E["Transformation du câblage"]
    E --> F["Tests et contrôles d'architecture"]
    F -- succès --> G["Proposition de fusion"]
    F -- échec --> H["Retour à l'état initial"]
```

### Garanties « sans rien perdre »

1. Le code métier n'est pas réécrit.
2. Le code écrit à la main est séparé du code généré et n'est jamais écrasé.
3. Chaque bascule est simulée, versionnée et réversible dans le code.
4. Les données sont sauvegardées, copiées puis vérifiées avant toute suppression.
5. Les URL et les contrats d'API publics restent identiques.

### Limite à annoncer clairement

Passer aux microservices change le comportement : un appel local devient un appel réseau et une transaction unique peut être coupée en deux. L'outil doit **détecter** ces cas, proposer une solution (outbox, saga, idempotence) et demander une décision. Il ne doit pas les transformer en silence.

---

## 6. Fonctionnalités intégrées

| Domaine | Contenu |
|---|---|
| Web | Routes, contrôleurs, middlewares, sessions, formulaires et validation |
| Données | ORM, repositories, migrations ; PostgreSQL, MySQL, SQLite, puis d'autres par adaptateurs |
| API | REST, OpenAPI et Swagger générés |
| Authentification | Comptes, rôles, MFA, connexion par réseaux sociaux préconfigurés |
| Temps réel | WebSocket |
| Communication | E-mails et autres notifications |
| Administration | Dashboard préconfiguré |
| Exploitation | Logs, métriques, traces, health checks |
| Documentation | Documentation du code et de l'API générée |

Chaque fonctionnalité est un module activable :

```bash
fw add auth
fw add websocket
fw add dashboard
```

---

## 7. Frontend

1. **Atomic design** : atomes, molécules, organismes, gabarits, pages.
2. **Langage de templating simple**, vérifié à la compilation.
3. **Templates prêts à l'emploi** : connexion, dashboard, formulaires, e-mails.
4. **Design system manipulable** : couleurs, typographies et espacements modifiables en un seul endroit.

```mermaid
flowchart LR
    T["Design tokens"] --> A["Atomes"] --> M["Molécules"] --> O["Organismes"] --> G["Gabarits"] --> P["Pages"]
```

---

## 8. Sécurité

**Activée par défaut**, quelle que soit l'architecture :

1. protection CSRF, en-têtes HTTP, cookies sûrs, limitation de débit ;
2. requêtes paramétrées et échappement automatique dans les templates ;
3. mots de passe hachés avec Argon2id, aucune cryptographie maison ;
4. autorisation « refus par défaut » ;
5. secrets masqués dans les logs ;
6. audit des dépendances et SBOM dans la CI ;
7. en microservices : identité de service et mTLS.

---

## 9. Qualité et conventions

1. **SOLID et DRY** encouragés par les générateurs et la structure ; leur respect complet reste vérifié en revue de code.
2. **Limites configurables** : lignes par fichier et par fonction, complexité.
3. **Dépendances interdites** détectées automatiquement entre couches et modules.
4. **Tests et mocks** générés avec chaque service et repository.
5. **Travail collaboratif** : mêmes conventions pour toute l'équipe, décisions d'architecture consignées (ADR), modules avec responsables.

```bash
fw generate resource Produit   # modèle, repository, service, contrôleur, URL, tests
fw check                       # format, lint, tests, sécurité, architecture
```

---

## 10. Briques techniques proposées

| Besoin | Candidat |
|---|---|
| Runtime et HTTP | Tokio, Axum, Tower |
| ORM et SQL | SeaORM ou SQLx |
| OpenAPI | utoipa |
| Templates | Askama |
| Logs et traces | tracing, OpenTelemetry |
| E-mail | lettre |
| CLI | clap |

---

## 11. Feuille de route

| Étape | Contenu | Critère de réussite |
|---|---|---|
| 1. Socle | CLI, manifeste, monolithe modulaire, ORM, migrations | Une application CRUD complète |
| 2. Complet | Auth, sessions, formulaires, OpenAPI, sécurité | Une application réelle déployée |
| 3. Choix | Assistant, N-tiers et hexagonal | Même métier généré dans les deux |
| 4. Évolution | `fw evolve` : N-tiers vers modulaire | Tests identiques avant et après |
| 5. Distribution | Événementiel puis microservices | Un module extrait sans réécrire le métier |
| 6. Écosystème | Frontend, dashboard, WebSocket, mail, plugins | Premiers contributeurs externes |

**Premier prototype conseillé :** un petit projet à deux modules, dont un extrait en service séparé. Il validera l'idée centrale avant de construire le reste.

---

## 12. Risques et décisions ouvertes

| Risque | Réponse |
|---|---|
| Périmètre trop large | Livrer par étapes |
| Transformation qui casse du code personnalisé | Zones séparées, simulation, tests |
| Abstractions trop lourdes | N'imposer que ce que l'architecture choisie exige |
| Temps de compilation | Découpage en crates, fonctionnalités optionnelles |

**À décider :** ORM (SeaORM ou SQLx), licence, frontend rendu côté serveur ou API avec client séparé.
