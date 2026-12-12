# Application Suites

Cette application permet de définir jusqu'à quatre suites `U`, `V`, `W` et
`X`, de consulter leurs valeurs dans un tableau et de les représenter sur un
graphe. Elle prend en charge les suites explicites, les récurrences d'ordre 1
et les récurrences d'ordre 2.

Le code est divisé en petits modules. Les calculs de récurrence, la gestion des
noms et les calculs du repère sont séparés de l'interface afin d'être testés
sur ordinateur avec les mêmes fonctions Rust que celles du firmware.

## Organisation des fichiers

### Démarrage et état

| Fichier | Rôle |
| --- | --- |
| `Cargo.toml` | Déclare l'application, sa bibliothèque statique et ses dépendances. |
| `build.rs` | Génère les textes traduits depuis la section `suite` des fichiers de `languages/`. |
| `src/lib.rs` | Point d'entrée minimal : déclare les modules, l'icône et l'enregistrement de l'application auprès d'UnboundOS. |
| `src/app.rs` | Crée l'état, coordonne les entrées, la compilation et les trois écrans, puis affiche les raccourcis. |
| `src/model.rs` | Définit une suite, son type, les onglets, les fenêtres modales et l'état complet de l'application. Il garde également l'arène mathématique à une adresse stable. |
| `src/constants.rs` | Regroupe les limites, les dimensions du graphe, les couleurs et les noms `U`, `V`, `W`, `X`. |
| `src/strings.rs` | Inclut les traductions générées pendant la construction. |

### Suites et calculs

| Fichier | Rôle |
| --- | --- |
| `src/sequences.rs` | Ajoute ou supprime une suite. Après une suppression, il renomme les références internes des suites décalées. |
| `src/sequence_names.rs` | Produit les noms et valeurs par défaut, transforme `Vn`/`Vnm1` en variables comprises par le moteur et gère le renommage. |
| `src/compiler.rs` | Réinitialise l'arène puis analyse et compile toutes les expressions modifiées. |
| `src/evaluation.rs` | Évalue une valeur ou parcourt une plage complète. Le parcours linéaire évite de recalculer une récurrence depuis son début pour chaque point du graphe. |
| `src/sequence_math.rs` | Contient les algorithmes purs des récurrences d'ordre 1 et 2, notamment la convention correcte de l'indice `n`. |
| `src/numbers.rs` | Analyse les nombres avec point, virgule et notation scientifique, puis les affiche avec une précision adaptée. |

### Saisie et navigation

| Fichier | Rôle |
| --- | --- |
| `src/input.rs` | Traduit les touches physiques en changement d'onglet, sélection, zoom, trace ou ouverture d'une fenêtre. |
| `src/editor.rs` | Gère le curseur UTF-8, l'insertion, l'effacement et les touches mathématiques pendant l'édition d'une expression. |
| `src/trace.rs` | Gère le suivi d'une valeur sur le graphe, le changement de suite et le déplacement automatique du repère. |
| `src/table.rs` | Normalise l'intervalle du tableau, borne le nombre de lignes et maintient la ligne sélectionnée visible. |

### Graphe et affichage

| Fichier | Rôle |
| --- | --- |
| `src/window.rs` | Calcule automatiquement les bornes du graphe, zoome, réinitialise le repère et convertit les coordonnées en pixels. |
| `src/graph_math.rs` | Contient les calculs purs du repère : pas de grille, arrondis et conversions en pixels. |
| `src/graph_grid.rs` | Dessine la grille, les axes et leurs valeurs avec un pas lisible. |
| `src/graph_view.rs` | Parcourt les suites, dessine leurs points et segments, la légende et le curseur de trace. |
| `src/expressions_view.rs` | Affiche la liste des suites, les valeurs initiales, le curseur d'édition et les erreurs d'expression. |
| `src/table_view.rs` | Affiche les indices et les valeurs du tableau avec la cellule sélectionnée. |
| `src/view.rs` | Dessine les trois onglets de navigation. |
| `src/drawing.rs` | Fournit les petites commandes de dessin partagées par le graphe et sa grille. |

### Fenêtres de réglage

| Fichier | Rôle |
| --- | --- |
| `src/modals.rs` | Distribue l'affichage vers la fenêtre actuellement ouverte. |
| `src/add_modal.rs` | Choisit entre suite explicite, récurrence d'ordre 1 et récurrence d'ordre 2. |
| `src/options_modal.rs` | Gère la visibilité, l'édition, les valeurs initiales et la suppression d'une suite. |
| `src/initials_modal.rs` | Modifie les valeurs initiales. Les changements restent temporaires jusqu'à OK/EXE ; Retour les annule. |
| `src/delete_modal.rs` | Demande une confirmation avant de supprimer une suite. |
| `src/table_settings.rs` | Modifie les indices de début et de fin du tableau. Retour annule les changements. |

## Circulation des données

```text
Touches
  │
  ▼
input.rs ──► editor.rs ──► compiler.rs
  │                              │
  ├──► fenêtres                  ▼
  ├──► trace.rs              model.rs
  │                              │
  ▼                              ├──► evaluation.rs ──► sequence_math.rs
app.rs ──────────────────────────┼──► expressions_view.rs
                                 ├──► graph_view.rs
                                 └──► table_view.rs
```

L'arène du moteur mathématique est réinitialisée lors de chaque recompilation
complète. Les expressions compilées ne doivent donc pas être conservées en
dehors de `State` ni survivre à l'appel suivant de `compiler::recompile`.

## Convention des récurrences

Une récurrence d'ordre 1 est affichée sous la forme :

```text
U(n+1) = expression utilisant U(n) et n
```

Pour calculer `U1`, le moteur évalue donc l'expression avec `n = 0`. Par
exemple, avec `U0 = 1` et `U(n+1) = U(n) + n`, les valeurs sont
`1, 1, 2, 4, 7, ...`.

Une récurrence d'ordre 2 utilise `U(n)` et `U(n-1)`, avec deux valeurs
initiales `U0` et `U1`. Elle est également affichée sous la forme `U(n+1)` :
le terme suivant est calculé à partir des deux termes précédents.

Les textes par défaut utilisent toujours le nom réel de la suite. La deuxième
suite contient donc `Vn` et `Vnm1`, jamais `Un` ou `Unm1`. Lorsqu'une suite est
supprimée, les références propres des suites suivantes sont renommées pour
rester valides.

## Navigation

- Gauche et droite changent d'onglet. Dans le tableau, `Shift` avec gauche ou
  droite change d'onglet afin que les flèches seules puissent sélectionner les
  cellules.
- Dans la liste, `OK` édite une suite, `EXE` ouvre ses options et la touche
  d'effacement demande sa suppression.
- Dans le graphe, `+` et `-` zooment, `Shift` avec les flèches déplace le
  repère et `OK` restaure le cadrage automatique.
- La flèche bas active la trace. Gauche et droite changent l'indice ; haut et
  bas changent la suite suivie.
- Dans le tableau, `OK` ouvre le réglage de l'intervalle.
- Les valeurs initiales acceptent `1,5`, `1.5`, `-2e3` et `4E-2`.
- Les suites récursives n'acceptent pas d'indice négatif et leur calcul est
  limité à 10 000 termes pour préserver la réactivité du N0120.

## Où effectuer une modification ?

| Besoin | Fichier principal |
| --- | --- |
| Ajouter un type ou changer une équation affichée | `src/model.rs` et `src/sequence_math.rs` |
| Changer les valeurs par défaut ou les noms | `src/sequence_names.rs` |
| Modifier une touche ou la navigation | `src/input.rs`, `src/editor.rs` ou `src/trace.rs` |
| Modifier l'évaluation | `src/evaluation.rs` |
| Modifier le format des nombres | `src/numbers.rs` |
| Modifier le tableau | `src/table.rs`, `src/table_view.rs` et `src/table_settings.rs` |
| Modifier le cadrage ou le zoom | `src/window.rs` et `src/graph_math.rs` |
| Modifier le tracé | `src/graph_view.rs` et `src/graph_grid.rs` |
| Modifier les options d'une suite | `src/options_modal.rs` ou `src/initials_modal.rs` |
| Modifier un texte visible | `languages/fr.json`, `languages/en.json` et `languages/nl.json` |

## Tests

Les tests propres à l'application se trouvent dans `tests/suite/` :

- `engine_harness.rs` compile directement le véritable cœur Rust. Il couvre
  les saisies numériques, les cas invalides, l'affichage adaptatif, les deux
  types de récurrence, leurs indices, les noms U/V/W/X, le renommage après une
  suppression et les calculs du repère ;
- `test_suite.py` compile et exécute ce harnais, puis vérifie le découpage en
  modules et l'indépendance du cœur testable ;
- `test_emulator.py` construit le firmware et parcourt l'ajout de suites, les
  options, le graphe, la trace, le tableau et ses réglages dans l'émulateur
  N0120 sans affichage.

Pour lancer tous les tests :

```sh
python3 -m unittest discover -s tests/suite -p 'test_*.py' -v
```

Vérifications complémentaires :

```sh
cargo check --package librecalc-suite
cargo clippy --package librecalc-suite --no-deps -- -D warnings
make all BOOT=suite
```

Le test d'émulation est ignoré proprement si l'émulateur N0120 n'est pas
installé à côté du dépôt. Un autre emplacement peut être fourni avec la
variable `EMULATOR`.

## Contraintes techniques

- L'application est `no_std` et doit rester légère pour le N0120.
- `numbers.rs`, `sequence_math.rs`, `sequence_names.rs` et `graph_math.rs` ne
  doivent pas dépendre de Graphite ni de l'ABI du système.
- La longueur d'une expression, le nombre de suites, la taille du tableau et
  la profondeur maximale d'une récurrence sont définis dans `constants.rs`.
- Toute modification d'une règle de récurrence ou de format numérique doit
  être ajoutée au harnais Rust avant de modifier l'interface qui l'utilise.
