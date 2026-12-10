# Banc de tests NWA

Ce dossier vérifie le chargeur NWA sans écrire sur une calculatrice physique.
Les tests utilisent tous les fichiers ELF relogeables présents dans
`examples_nwa/` et contrôlent le même contrat que le driver de
`kernel/src/nwa_driver/`.

## Lancer les tests

Depuis la racine du dépôt :

```sh
make all
python3 -m unittest discover -s tests/nwa -p 'test_*.py' -v
```

`make all` est nécessaire parce que certains tests lisent les adresses réelles
des shims EADK dans `build/librecalc-kernel.elf`.

## Contenu des suites

### `test_nwa.py`

Cette suite couvre le contrat général du format et du driver :

- validation des en-têtes ELF ARM relogeables et des tables de sections ;
- relocations ARM/Thumb (`ABS32`, `REL32`, appels et sauts Thumb) ;
- résolution des symboles EADK et rejet des symboles inconnus ;
- placement de `.data`, `.bss`, du tas et des données externes dans la fenêtre
  RAM NWA ;
- calcul des slots en Flash, en évitant le secteur des réglages ;
- protocole USB dédié aux NWA, finalisation et invalidation des anciens
  formats ;
- shims d'affichage, clavier, temps, aléatoire et stockage `stdio` de newlib ;
- capture des faults (`PC`, `LR`, `CFSR`, `MMFAR`, `BFAR`, `xPSR`) ;
- nettoyage complet de la RAM NWA à la fermeture.

Le test de `paper.nwa` conserve aussi une vérification précise de la première
écriture dans `.bss`, car cette instruction a révélé le défaut MPU initial.

### `test_launch_path.py`

Cette suite rejoue le chemin complet d'un lancement, depuis l'image stockée en
Flash jusqu'au premier point d'entrée :

1. reconstruction des secteurs NOR dans un ordre qui ne détruit pas les tables
   de relocation encore utiles ;
2. calcul des adresses finales des sections ;
3. réservation et visibilité MPU de toute la fenêtre RAM ;
4. copie de `.data`, mise à zéro de `.bss` et résolution de l'entrée Thumb ;
5. vérification de chaque pointeur `ABS32` relogé.

Il s'agit d'un modèle déterministe : il n'exécute pas le code ARM arbitraire
contenu dans les NWA.

### `test_driver_bench.py`

Cette suite est le banc de robustesse du driver. Elle vérifie notamment :

- que le driver reste découpé en modules de taille bornée ;
- les alignements, indices, bornes et types de relocation de tous les exemples ;
- les en-têtes volontairement malformés ;
- les transitions NOR qui exigent un effacement avant reprogrammation ;
- le tampon temporaire de relocation et la restitution de sa RAM après chaque
  reconstruction de secteur ;
- l'absence de toute écriture NWA dans la Flash du bootloader.

### `test_memory_reclaim.py`

Cette suite modélise les 112 pages physiques du N0120 et vérifie la politique
de récupération dynamique :

- une application native peut utiliser la fenêtre NWA lorsqu'elle est libre ;
- une croissance de tas qui manque de pages ferme un processus suspendu puis
  réussit au second essai ;
- les liens parent/enfant sont réparés lorsqu'un parent est évincé ;
- un lancement NWA ferme les processus existants avant de réserver sa fenêtre ;
- la sortie du NWA rend immédiatement toutes ses pages disponibles ;
- le tampon de relocation de 64 Kio est alloué puis libéré uniquement pendant
  la reconstruction d'un secteur NOR.

## Test sur le véritable CPU émulé

Les suites Python prouvent les invariants du format, mais elles ne remplacent
pas l'exécution ARM. Pour reproduire un fault ou vérifier une application NWA
complète, construire le firmware puis utiliser l'émulateur N0120 décrit dans
`AGENTS.md` :

```sh
make all
make emulator
```

Le mode headless `--exercise` permet ensuite d'envoyer des touches et de sauver
les images LCD. Pour une adresse de fault, utiliser
`arm-none-eabi-addr2line -fe build/librecalc-kernel.elf <adresse>` pour le
noyau, ou l'ELF NWA d'origine lorsque le `PC` se trouve dans son code exécuté
directement depuis la Flash externe.

Une panne signalée par `unsupported instruction` est une limite de
l'émulateur, pas une preuve de défaut dans le driver NWA.
