# Gestionnaire USB UnboundOS

Cette page statique utilise WebUSB. Servez-la en HTTPS, ou depuis `localhost`,
avec Chrome ou Chromium.

## Formats

- **App** : binaire compilé par UnboundOS (`.bin`), exactement 64 KiB, avec
  `LCAP` et le schema `2` au début du fichier. L’adresse doit être un secteur
  d’app aligné sur 64 KiB.
- **Script** : fichier `.py` envoyé comme contenu brut. Le firmware répond
  encore « non supporté » tant que Python n’est pas intégré.
- **Application NWA** : fichier `.nwa` ELF32 ARM relocatable produit par
  `nwlink`. Le kernel vérifie les sections, les relocations et les symboles
  EADK, puis l’installe dans le stockage NWA. Les applications sont ensuite
  ouvertes et supprimées depuis l’app système **NWA**.

Les NWA sont stockées après le slot d’app utilisateur, autour de
`0x90210000`. Le secteur des réglages (`0x903F0000`) est sauté. L’adresse
`0x08…` et le bootloader restent totalement hors du protocole USB de cette
page.

Les mises à jour du firmware se font avec le DFU du bootloader, pas avec cette
page. Utilisez `build/librecalc-ext.dfu` pour une récupération externe.

La page ne connaît aucune commande d’écriture vers la Flash interne située à
`0x08000000`.
