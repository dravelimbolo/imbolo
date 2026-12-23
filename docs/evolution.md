# Évolution de l'architecture

## Conventions lues par l'outil

| Élément | Convention |
|---|---|
| Module | `modules/<nom>`, avec une fonction publique `build` rendant `router`, et `contract` si d'autres modules en dépendent |
| Paramètres de `build` | `Transactions` et `Arc<dyn Contrat>` |
| Contrat | Un seul trait public dans `contracts/<nom>`, dont le paquet se nomme `<nom>-contract` |
| Opération | `async fn(&self, ...) -> Result<T>`, sans référence ni type générique, avec des types sérialisables |
| Câblage | Dossier `generated`, entièrement produit par `fw generate wiring` |

Une opération impossible à transporter est refusée avec une explication.

## Simuler

```bash
fw evolve --to microservices --module commandes --plan
```

Le plan liste les fichiers, les données, les appels qui deviennent distants et les transactions coupées. Il n'écrit rien.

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
