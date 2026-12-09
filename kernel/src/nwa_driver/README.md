# NWA driver

Ce dossier contient le chargeur des applications NWA pour UnboundOS. Il ne
modifie pas le bootloader et ne fournit aucun accès à la zone `0x08`.

## Organisation

- `format.rs` valide l'ELF relogeable, extrait les métadonnées et résout les
  symboles importés.
- `relocation.rs` décode les relocations ARM et reconstruit uniquement les
  secteurs NOR concernés avant de les reprogrammer. Le transfert USB écrit
  d'abord l'ELF brut ; les relocations qui nécessitent un passage de bit `0` à
  `1` ne peuvent donc pas être appliquées directement, car la NOR ne sait que
  programmer `1` vers `0` sans effacement.
- Le driver utilise un tampon fixe d'un secteur (64 KiB) réservé au kernel,
  hors de l'allocateur des applications. Il traite les secteurs dans un ordre
  qui conserve les tables de relocation encore nécessaires ; aucune copie
  géante de l'ELF ni allocation contiguë dépendante de `home` n'est exigée.
- `runtime.rs` prépare `.data`, `.bss` et la zone de compatibilité newlib.
- `storage.rs` gère les enregistrements, le checksum, l'installation, la liste,
  le lancement et la suppression.
- `shims.rs` expose les symboles EADK et les traduit vers les syscalls
  UnboundOS, avec validation des pointeurs côté kernel.

## Installation USB en deux phases

Le protocole USB ne copie jamais un fichier NWA complet en RAM. Le navigateur
envoie d'abord `SEND_NWA_PLACE` avec la taille du fichier. Le kernel réserve un
slot libre aligné sur 64 KiB et renvoie son adresse en Flash externe dans une
réponse de cinq octets (`STATUS_NWA_PLACE` puis l'adresse little-endian).

Le navigateur envoie ensuite `SEND_FILES` avec cette adresse et le même nombre
d'octets. Le kernel n'accepte que la réservation active, reçoit les paquets de
64 octets et programme directement des pages de 256 octets dans le slot. Le
slot ne devient visible dans la liste NWA qu'après validation, relocations et
écriture de l'enregistrement final. Une interruption laisse donc seulement un
slot non installé, jamais une entrée partiellement valide.

Le fichier `kernel/src/nwa.rs` est volontairement une petite façade afin de
conserver les mêmes appels pour le reste du kernel.

## Diagnostic

Les faults NWA sont capturés dans `kernel/src/process.rs` avec `PC`, `LR`,
`xPSR`, `CFSR`, `HFSR`, `MMFAR` et `BFAR`. Les adresses MMFAR/BFAR ne sont
interprétables que si le bit de validité correspondant est présent dans CFSR.
Le banc reproductible se trouve dans `tests/nwa/`.
