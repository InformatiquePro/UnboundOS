# Gestionnaire USB UnboundOS

Cette page statique utilise WebUSB. Servez-la en HTTPS, ou depuis `localhost`,
avec Chrome ou Chromium.  

Thème inspiré du site d'Omarchy.  

Supporte l'anglais et le français, langue définis dans le fichier `locales.json`.  

## Formats

- **App** : binaire compilé par UnboundOS (`.bin`), exactement 64 KiB, avec
  `LCAP` et le schema `2` au début du fichier. L’adresse doit être un secteur
  d’app aligné sur 64 KiB.
- **Script** : fichier `.py` UTF-8. Le nom (ASCII, 1 à 40 caractères, avec lettres,
  chiffres, tirets ou underscores, sans chiffre initial) et le
  contenu (32 Kio maximum) sont enregistrés dans le stockage persistant de
  l’application Python.
- **Application NWA** : fichier `.nwa` ELF32 ARM relocatable produit par
  `nwlink`. Le kernel vérifie les sections, les relocations et les symboles
  EADK, puis l’installe dans le stockage NWA. Les applications sont ensuite
  ouvertes et supprimées depuis l’app système **NWA**.
- **Thème** : bundle `.theme` (LCTH v1/v2, 64 Kio) ou `.themes` (LCTH v3,
  jusqu’à 1 Mio) produit par `tools/theme_builder.py`. Le navigateur
  envoie d’abord `INIT_THEME` avec la taille exacte. Le kernel répond avec un
  emplacement uniquement si la Flash partagée dispose de la place nécessaire,
  puis n’autorise `SEND_THEME` que pour cette adresse et cette taille. Une
  réponse « espace insuffisant » arrête le transfert avant toute écriture.

Les NWA et les thèmes partagent dynamiquement la zone située après les apps
intégrées, de `0x90340000` à `0x90780000`. Aucun espace fixe n’est réservé aux
thèmes. Le secteur des réglages (`0x90780000`) est séparé du slot utilisateur
(`0x90790000`). Un bundle incomplet ou
dont la somme de contrôle est invalide n’occupe pas d’emplacement. L’adresse
`0x08…` et le bootloader restent totalement hors du protocole USB de cette
page.

Les mises à jour du firmware se font avec le DFU du bootloader, pas avec cette
page. Utilisez `build/librecalc-ext.dfu` pour une récupération externe.

La page ne connaît aucune commande d’écriture vers la Flash interne située à
`0x08000000`.

## Vitesse et compatibilité

Le navigateur négocie la taille logique avec le kernel. Les versions récentes
envoient des blocs de 256 octets, ensuite découpés par l’USB Full-Speed en
paquets physiques de 64 octets maximum. Une seule confirmation est attendue
par bloc logique.

Si le kernel ne publie pas cette capacité, la page revient automatiquement au
protocole historique de 64 octets. Un ancien flasheur reste également
compatible avec un kernel récent. Dans les deux modes, l’adresse d’une app
native est vérifiée par le kernel et l’adresse d’un NWA provient obligatoirement
de sa réservation préalable. Il en va de même pour un thème, avec une
autorisation invalidée après usage, erreur ou déconnexion.
