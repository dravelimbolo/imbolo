# Évolution de l'architecture

## Conventions lues par l'outil

| Élément | Convention |
|---|---|
| Module | `modules/<nom>`, avec une fonction publique `build` rendant `routes`, et `contract` si d'autres modules en dépendent |
| Paramètres de `build` | `Transactions` et `Arc<dyn Contrat>` |
| Contrat | Un seul trait public dans `contracts/<nom>`, dont le paquet se nomme `<nom>-contract`. Dans un monolithe : `modules/<nom>/src/contract.rs`, déclaré par `pub mod contract;` |
| Opération | `async fn(&self, ...) -> Result<T>`, sans référence ni type générique, avec des types sérialisables |
| Câblage | Dossiers `generated` et `deploiement`, entièrement produits par `fw generate wiring` |

Une opération impossible à transporter est refusée avec une explication.

## Simuler

```bash
fw evolve --to microservices --module commandes --plan
```

Le plan liste les fichiers, les données, les appels qui deviennent distants et les transactions coupées. Il n'écrit rien.

## Appliquer

```bash
fw evolve --to microservices --module commandes --decision passer_commande=saga --apply
```

```mermaid
flowchart TD
    A["Arbre Git propre, décisions prises"] --> B["Espace de travail séparé"]
    B --> C["Tests avant"]
    C -- "succès" --> D["Transformation du câblage"]
    D --> E["Règles, puis mêmes tests"]
    E -- "succès" --> F["Branche evolution/commandes-microservices"]
    C -- "échec" --> Z["Aucun changement"]
    E -- "échec" --> Z
```

Le dossier courant ne change pas. La branche se relit puis se fusionne. L'outil refuse toute modification d'un fichier absent du plan, donc du code métier.

Les tests HTTP reçoivent l'adresse de l'application dans `BASE_URL`. Après une extraction, ils ont besoin de tous les processus. Cette commande les lance puis exécute les tests :

```bash
fw check --only tests
```

## Revenir en arrière

```bash
fw evolve rollback
```

La dernière évolution fusionnée est annulée par un nouveau commit, vérifié par les mêmes tests. Le travail ajouté depuis est conservé. S'il touche les mêmes lignes, l'outil s'arrête et indique les fichiers.

Le retour concerne le code. Les données écrites par le service extrait restent à reprendre à la main.

## Transactions coupées

Une transaction locale annule tout en une fois et reste isolée. Entre deux services, ces garanties disparaissent.

| Stratégie | État |
|---|---|
| Saga : étapes idempotentes, annulées par compensation | Disponible |
| Outbox : messages enregistrés puis livrés | Prévue au jalon J5 |

L'idempotence seule ne suffit pas : elle évite de répéter une étape, sans défaire une étape réussie. La saga l'utilise.

## Communication après extraction

```mermaid
flowchart LR
    U["Utilisateur"] --> A["Application : adresse publique"]
    A -- "relais /commandes" --> S["Service commandes"]
    S -- "contrat catalogue, jeton" --> I["Application : adresse interne"]
```

| Variable | Processus | Rôle |
|---|---|---|
| `FW_ADDRESS` | Tous | Adresse publique, `127.0.0.1:3000` par défaut |
| `FW_INTERNAL_ADDRESS` | Processus exposant un contrat | Adresse réservée aux services, `127.0.0.1:3100` par défaut |
| `FW_<MODULE>_URL` | Application | Adresse publique du service relayé |
| `FW_<MODULE>_INTERNAL_URL` | Appelant | Adresse interne du processus qui exécute le module |
| `FW_INTERNAL_TOKEN` | Tous | Jeton partagé, au moins 32 caractères |

## Limites

1. Les échanges entre services ne sont pas chiffrés. Ils restent sur une adresse locale ou un réseau privé jusqu'à l'ajout de mTLS au jalon J5.
2. Une compensation interrompue par l'arrêt du processus n'est pas reprise.
3. Un appel entre modules suivi d'une écriture, sans `begin_shared`, n'est pas reconnu comme une transaction. Les appels devenus distants sont tous listés pour permettre cette vérification.
4. Le projet doit être à la racine de son dépôt Git. Les dépendances locales situées hors du dépôt ne sont pas trouvées depuis l'espace de travail séparé, sauf avec un chemin absolu.
5. Les fichiers ignorés par Git, comme `.env`, sont absents pendant la vérification.
6. Une interruption brutale laisse l'espace de travail en place. L'outil indique alors la commande pour le retirer.
7. Seule l'extraction d'un module d'un monolithe modulaire est disponible.
