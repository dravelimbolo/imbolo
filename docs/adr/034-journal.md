# 034. Noter les actions à la règle d'accès

Statut : acceptée

## Contexte

L'administration notait elle-même ce qu'elle faisait. Une modification par les pages du site, par un client ou par l'API restait invisible. Noter dans chaque écran aurait demandé le même code partout, avec un oubli possible à chaque nouvel écran.

## Décision

1. La règle d'accès écrit la ligne. Elle est le seul passage commun à toutes les adresses, elle connaît la personne et elle voit si la réponse est un succès.
2. Le service annonce ce qui a changé avec `journal::note`. Lui seul connaît l'élément et peut comparer ses champs.
3. Sans annonce, le droit demandé suffit à écrire une ligne plus courte. Un achat ou une préférence, protégés par la seule connexion, ne remplissent pas le journal.
4. Le module `auth` garde les lignes, reçues par son contrat. Un module placé dans un autre service passe donc par le même chemin.
5. Aucune adresse ne permet plus d'écrire une ligne à la main.

```mermaid
flowchart LR
    R["Règle d'accès"] --> S["Service"]
    S --> N["note : élément<br>et champs"]
    N --> R2["Réponse<br>réussie"]
    R2 --> J["Contrat auth,<br>journal"]
```

## Conséquences

1. Le journal s'écrit après l'action, hors de sa transaction. Une panne du journal ne bloque personne, mais la ligne manque et l'erreur part dans la sortie du serveur.
2. Une modification lit l'élément avant de l'écrire, soit une lecture de plus.
3. Un projet créé avant cette décision ajoute une fonction à son contrat `auth`. `fw doctor` le signale.
