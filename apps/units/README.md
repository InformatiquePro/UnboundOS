# Application Units

Ce dossier contient le convertisseur d'unités et le mini-moteur de calcul
physique d'UnboundOS. L'application accepte des valeurs simples, des calculs
avec plusieurs unités et des conversions explicites.

Exemples :

```text
1,5 L en mL
9 mol.L-1 en mmol/L
0.5 mol.L-1 * 200 mL -> mmol
0.5 * 1200 kg * (90 km/h)^2 -> kJ
-40 °C en °F
```

Le moteur mathématique ne dépend ni de Graphite ni du système UnboundOS. Il
peut donc être compilé et testé directement sur l'ordinateur, tandis que les
modules d'interface restent spécifiques à la calculatrice.

## Organisation du dossier

```text
apps/units/
├── Cargo.toml
├── README.md
└── src/
    ├── lib.rs
    ├── app.rs
    ├── view.rs
    ├── modals.rs
    ├── presets.rs
    ├── strings.rs
    ├── engine.rs
    ├── normalize.rs
    ├── request.rs
    ├── lexer.rs
    ├── parser.rs
    ├── unit_parser.rs
    ├── catalog.rs
    ├── dimension.rs
    ├── conversion.rs
    ├── formatting.rs
    └── error.rs
```

## Rôle de chaque fichier

### Entrée et interface

| Fichier | Rôle |
| --- | --- |
| `Cargo.toml` | Déclare l'application et ses dépendances Graphite et UnboundOS. |
| `src/lib.rs` | Point d'entrée minimal. Déclare les modules et enregistre l'application ainsi que son icône. |
| `src/app.rs` | Contient l'état général de l'application : expression, unité cible, résultat et fenêtre ouverte. Centralise aussi les actions comme effacer, choisir une cible ou charger une formule. |
| `src/view.rs` | Dessine l'écran principal, le champ de saisie, les résultats SI, les conversions suggérées et les erreurs. |
| `src/modals.rs` | Gère la fenêtre de la boîte à outils et ses onglets Formules, Conversion et Unités. |
| `src/presets.rs` | Contient les formules de physique et chimie, les unités cibles proposées et les groupes de la boîte à outils. |
| `src/strings.rs` | Fournit le petit sélecteur français/anglais utilisé par l'interface. |

### Moteur de calcul

| Fichier | Rôle |
| --- | --- |
| `src/engine.rs` | Façade du moteur. Enchaîne la normalisation, l'analyse, le calcul et la production des conversions affichables. |
| `src/normalize.rs` | Convertit les variantes saisies par l'utilisateur vers une écriture commune : virgule décimale, `µ`, `×`, `→`, `°` et exposants Unicode. |
| `src/request.rs` | Sépare l'expression de l'unité cible. Reconnaît `->`, `→`, `en`, `in` et `to`, tout en distinguant le mot anglais `in` du symbole du pouce. |
| `src/lexer.rs` | Découpe l'expression normalisée en nombres, unités, opérateurs, puissances et parenthèses. |
| `src/parser.rs` | Applique les priorités de calcul, vérifie les dimensions et traite les puissances, les températures signées et les quantités juxtaposées comme `2 h 30 min`. |
| `src/unit_parser.rs` | Analyse une unité simple ou composée telle que `km/h`, `mol.L-1`, `g.cm-3` ou `kg.m.s^-2`. |
| `src/catalog.rs` | Catalogue central des unités, facteurs SI, décalages de température et préfixes métriques. |
| `src/dimension.rs` | Représente les six dimensions de base utilisées par le moteur et construit les dimensions dérivées. |
| `src/conversion.rs` | Convertit une quantité SI vers une unité cible et construit les suggestions adaptées à sa dimension. |
| `src/formatting.rs` | Formate les nombres pour l'écran et calcule les puissances entières sans dépendre de `std`. |
| `src/error.rs` | Définit les erreurs structurées et leurs messages français et anglais. |

## Parcours d'une saisie

```text
Texte saisi
    │
    ▼
normalize.rs ──► request.rs ──► lexer.rs ──► parser.rs
                                            │
                         catalog.rs ◄── unit_parser.rs
                                            │
                                            ▼
                                      Quantité SI
                                            │
                                            ▼
                          conversion.rs + formatting.rs
                                            │
                                            ▼
                                      view.rs / modals.rs
```

1. `normalize.rs` rend les variantes visuelles équivalentes.
2. `request.rs` sépare éventuellement la cible de conversion.
3. `lexer.rs` identifie les éléments de l'expression.
4. `parser.rs` effectue le calcul en transportant les dimensions physiques.
5. `conversion.rs` vérifie la compatibilité de la cible et prépare les autres
   unités utiles.
6. `view.rs` affiche le résultat ou le message d'erreur approprié.

## Saisies reconnues

### Séparateurs de conversion

Les formes suivantes sont équivalentes :

```text
1 L -> mL
1 L → mL
1 L en mL
1 L in mL
1 L to mL
```

### Variantes typographiques

- `1,5 L` et `1.5 L` sont acceptés.
- `µL`, `μL` et `uL` sont équivalents.
- `mol.L-1`, `mol/L`, `mol.L^-1` et `mol·L⁻¹` sont reconnus.
- `m2`, `m^2` et `m²` sont reconnus.
- `°C`, `degC`, `°F` et `degF` sont reconnus.
- `×`, `·` et `*` peuvent exprimer une multiplication.
- Les puissances de quantités sont possibles, par exemple `(90 km/h)^2`.
- Les mesures composées de même dimension sont additionnées : `2 h 30 min`
  ou `5 ft 2 in`.

## Compatibilité des dimensions

Une conversion est possible uniquement entre deux unités de même dimension.
Par exemple :

- `9 mol.L-1 en mmol/L` est valide, car les deux unités représentent une
  concentration molaire.
- `9 mol.L-1 en mL` est refusé avec « Unité cible incompatible », car une
  concentration ne peut pas être convertie directement en volume.
- `1 m + 20 cm` est valide, tandis que `1 m + 1 s` est refusé.

Le moteur travaille dans les six dimensions de base suivantes : longueur,
masse, temps, courant électrique, température et quantité de matière. Les
forces, pressions, énergies, concentrations et autres grandeurs sont dérivées
de ces dimensions.

## Où effectuer une modification ?

| Besoin | Fichier principal |
| --- | --- |
| Ajouter une unité ou un préfixe | `src/catalog.rs` |
| Ajouter une unité aux suggestions | `src/conversion.rs` |
| Ajouter une unité dans la boîte à outils | `src/presets.rs` |
| Ajouter une formule prédéfinie | `src/presets.rs` |
| Accepter une nouvelle écriture Unicode | `src/normalize.rs` |
| Changer la syntaxe des calculs | `src/lexer.rs` et `src/parser.rs` |
| Changer la syntaxe des unités composées | `src/unit_parser.rs` |
| Modifier une règle de conversion | `src/conversion.rs` |
| Modifier le format des nombres | `src/formatting.rs` |
| Ajouter ou traduire une erreur | `src/error.rs` |
| Modifier l'écran principal | `src/view.rs` |
| Modifier la boîte à outils | `src/modals.rs` |
| Modifier le comportement général | `src/app.rs` |

Lors de l'ajout d'une unité, il faut généralement mettre à jour le catalogue,
la liste des suggestions de sa dimension et éventuellement la boîte à outils.
Les tests doivent inclure au moins une conversion dans les deux sens et un cas
incompatible.

## Tests

Les tests se trouvent dans `tests/units/`.

Pour lancer toute la suite :

```sh
python3 -m unittest discover -s tests/units -p 'test_*.py' -v
```

La suite contient :

- `test_units.py`, le pilote Python qui compile et exécute le véritable moteur
  Rust et vérifie aussi le découpage architectural ;
- `engine_harness.rs`, les cas de conversion, calcul, Unicode, température,
  chimie, erreurs et préréglages exécutés par le pilote Python ;
- `test_emulator.py`, le scénario visuel et clavier dans l'émulateur N0120.

Le test d'émulateur est ignoré proprement si le binaire N0120 n'est pas présent.
Il peut être indiqué manuellement avec la variable `EMULATOR`.

Vérifications complémentaires :

```sh
cargo check --package librecalc-units
cargo clippy --package librecalc-units --no-deps -- -D warnings
make all BOOT=units
```

## Contraintes techniques

- L'application est `no_std` et doit rester légère pour la mémoire du N0120.
- Le moteur pur ne doit pas importer `graphite_ui` ni `librecalc_abi` afin de
  rester testable sur l'ordinateur.
- Les températures utilisent un facteur et un décalage. Elles ne doivent pas
  être traitées comme de simples unités multiplicatives.
- Les exposants d'une grandeur dimensionnée doivent être des entiers.
- Une valeur très proche de zéro est affichée comme `0` pour éviter les résidus
  d'arrondi tels que `5.6843e-14` après une conversion de température.
