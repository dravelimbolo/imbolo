# ADR 010 : Livrer les événements depuis la base du module

Statut : acceptée. Date : 2026-12-23.

## Contexte

Un module doit pouvoir prévenir les autres sans les attendre. Écrire la donnée puis envoyer l'événement en deux étapes en perdrait un à chaque arrêt mal placé.

## Décision

1. Un événement est un type de la crate de contrat du module émetteur, avec un nom stable.
2. L'abonné le déclare dans `fw.toml` : `ecoute = ["commandes"]`. Ce champ est distinct de `depend_de` : deux modules peuvent s'appeler dans un sens et s'écouter dans l'autre.
3. L'événement est écrit dans la même transaction de base que la donnée. Une tâche du même processus le livre ensuite.
4. Le chemin est le même pour un abonné local ou distant. Une extraction ne change donc pas le comportement.
5. Aucun courtier de messages n'est nécessaire.

```mermaid
flowchart LR
    U["Requête"] --> T["Transaction : donnée + événement"]
    T --> L["Tâche de livraison"]
    L -- "abonné local" --> A["Transaction : reçu + effet"]
    L -- "abonné distant" --> R["Adresse interne"] --> A
```

## Garanties

| Situation | Effet |
|---|---|
| Transaction annulée | Aucun événement |
| Arrêt avant la livraison | Livraison au redémarrage |
| Abonné en panne | L'émetteur répond, les autres abonnés reçoivent, la livraison est retentée |
| Même événement livré deux fois | Un seul effet, grâce au reçu écrit avec lui |
| Échecs répétés | Livraison mise de côté et signalée dans le journal |

L'ordre des événements n'est pas garanti.

## Refus

| Cas | Raison |
|---|---|
| Module émetteur ou abonné sans base | L'événement n'aurait pas de transaction où s'écrire |
| `ecoute` en monolithe ou en modulaire | Le projet passe d'abord en événementiel, choix visible dans `fw.toml` |
| Remplacer une transaction partagée par une simple décision `outbox` | La réponse à l'utilisateur changerait : il ne saurait plus aussitôt si le stock suffit. Le développeur réécrit ce cas d'usage avec un événement |

## Conséquences

1. Les tables `fw_outbox` et `fw_inbox` sont suivies à part des migrations du module. Sans cela, revenir en arrière bloquerait `fw migrate`.
2. La donnée d'un abonné est à jour après un court délai.
