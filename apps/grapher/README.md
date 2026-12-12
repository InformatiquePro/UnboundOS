# Application Grapher

Cette application permet de saisir jusqu'à quatre fonctions, de tracer leurs
courbes, de suivre un point et de consulter une table de valeurs. Elle accepte
les réglages numériques avec un point ou une virgule et avec une notation
scientifique, par exemple `0,1`, `1e-4` ou `-2.5E3`.

Le code est séparé en petits modules. Les calculs indépendants de l'écran sont
isolés afin d'être compilés et testés sur ordinateur avec exactement les mêmes
fonctions que celles utilisées sur la calculatrice.

## Organisation des fichiers

### Démarrage et données

| Fichier | Rôle |
| --- | --- |
| `Cargo.toml` | Déclare l'application, la bibliothèque statique et ses dépendances. |
| `src/lib.rs` | Point d'entrée minimal : déclare les modules, l'icône et l'enregistrement auprès d'UnboundOS. |
| `src/app.rs` | Crée l'état, coordonne les touches, la compilation et les trois vues, puis affiche les raccourcis. |
| `src/model.rs` | Définit les onglets, fonctions, types de fonctions, fenêtres modales et l'état complet du grapheur. Il conserve aussi l'arène du moteur mathématique à une adresse stable. |
| `src/constants.rs` | Regroupe les limites, couleurs, noms de fonctions et modèles d'équations. |
| `src/strings.rs` | Inclut les traductions générées par le script de construction. |

### Saisie et logique

| Fichier | Rôle |
| --- | --- |
| `src/input.rs` | Traduit les touches physiques en changement d'onglet, déplacement, zoom, trace ou ouverture d'une fenêtre. |
| `src/editor.rs` | Gère le curseur UTF-8, l'insertion, l'effacement et les touches mathématiques pendant l'édition d'une fonction. |
| `src/compiler.rs` | Réinitialise l'arène puis analyse et compile toutes les expressions modifiées. |
| `src/classification.rs` | Classe les expressions compilées : constante, affine, polynôme, rationnelle, trigonométrique, logarithmique, etc. |
| `src/formula.rs` | Analyse les exposants écrits explicitement, notamment les puissances élevées et négatives. |
| `src/numbers.rs` | Analyse et formate les nombres, normalise les intervalles et calcule sans débordement le nombre de lignes du tableau. |

### Graphe et trace

| Fichier | Rôle |
| --- | --- |
| `src/window.rs` | Réinitialise, déplace et zoome le repère ; convertit aussi les coordonnées en pixels. |
| `src/graph_math.rs` | Contient les calculs purs du repère : pas de grille, conversions et détection d'une discontinuité entre échantillons. |
| `src/graph_grid.rs` | Dessine la grille, les axes et leurs libellés avec un pas adapté au niveau de zoom. |
| `src/trace.rs` | Gère le curseur libre, le suivi d'une courbe, le changement de fonction et le déplacement automatique de la fenêtre. |
| `src/graph_view.rs` | Dessine les courbes et le curseur. Il vérifie un point intermédiaire avant de relier deux échantillons afin de ne pas traverser une asymptote. |
| `src/drawing.rs` | Fournit les petites commandes de dessin et lit l'unité d'angle du système. |

### Écrans et fenêtres

| Fichier | Rôle |
| --- | --- |
| `src/view.rs` | Dessine les onglets, la liste des fonctions et l'état vide. |
| `src/table_view.rs` | Affiche l'intervalle et les lignes de la table de valeurs avec une précision adaptée au pas. |
| `src/modals.rs` | Distribue l'affichage vers la fenêtre actuellement ouverte et partage les caractères autorisés dans un nombre. |
| `src/template_picker.rs` | Affiche et applique les modèles `x`, `x^2`, `1/x`, `sin(x)`, etc. |
| `src/table_settings.rs` | Modifie le début, la fin et le pas de la table. |
| `src/function_options.rs` | Gère la visibilité, le domaine de tracé et le démarrage du suivi d'une fonction. |

## Circulation des données

```text
Touches
  │
  ▼
input.rs ──► editor.rs ──► compiler.rs ──► classification.rs
  │                              │
  ├──► trace.rs                  ▼
  │                         model.rs
  ▼                              │
app.rs ──────────────────────────┼──► view.rs
                                 ├──► graph_view.rs
                                 ├──► table_view.rs
                                 └──► fenêtres de réglage
```

L'arène mathématique est réinitialisée avant une recompilation complète. Les
objets compilés ne doivent donc jamais être conservés en dehors de l'état ni
survivre à l'appel suivant de `compiler::recompile`.

## Comportements importants

- Les flèches gauche et droite changent d'onglet.
- Dans le graphe, `+` et `-` zooment, `Shift` avec les flèches déplace le
  repère et `OK` restaure la fenêtre par défaut.
- La flèche bas entre dans la trace. `OK` accroche ensuite le point à la courbe
  la plus proche ; haut et bas changent de fonction suivie.
- Dans la table, `OK` ouvre le réglage de l'intervalle.
- Les bornes et le pas acceptent la virgule, le point et `e`/`E`.
- Une table inclut sa borne finale lorsque le pas tombe dessus malgré les
  petites erreurs des nombres flottants. Elle reste limitée à 1 000 lignes.
- Les petits et grands nombres utilisent automatiquement assez de décimales
  ou une notation scientifique pour éviter plusieurs lignes visuellement
  identiques.
- Les puissances négatives telles que `x^-2` ou `x^(-12)` sont classées comme
  fonctions rationnelles et non comme polynômes.

## Où effectuer une modification ?

| Besoin | Fichier principal |
| --- | --- |
| Ajouter un modèle de fonction | `src/constants.rs` |
| Modifier une touche ou la navigation | `src/input.rs` ou `src/editor.rs` |
| Changer une règle de classification | `src/classification.rs` et `src/formula.rs` |
| Modifier les nombres ou le tableau | `src/numbers.rs` et `src/table_view.rs` |
| Modifier le zoom ou le repère | `src/window.rs` et `src/graph_math.rs` |
| Modifier le tracé des courbes | `src/graph_view.rs` |
| Modifier le suivi d'une courbe | `src/trace.rs` |
| Modifier la liste des fonctions | `src/view.rs` |
| Modifier un réglage | `src/table_settings.rs` ou `src/function_options.rs` |
| Modifier un texte visible | `languages/fr.json`, `languages/en.json` et `languages/nl.json` |

## Tests

Les tests propres au grapheur sont dans `tests/grapher/` :

- `engine_harness.rs` compile directement `numbers.rs`, `formula.rs` et
  `graph_math.rs`. Il couvre les saisies décimales et scientifiques, les cas
  invalides, les intervalles, l'affichage adaptatif, les exposants, la grille,
  les coordonnées et les discontinuités ;
- `test_grapher.py` compile et exécute ce véritable code Rust, puis contrôle le
  découpage et l'indépendance du cœur testable ;
- `test_emulator.py` construit le firmware et parcourt les modèles, le graphe,
  la trace, la table et ses réglages dans l'émulateur N0120 sans affichage.

Pour lancer toute la suite :

```sh
python3 -m unittest discover -s tests/grapher -p 'test_*.py' -v
```

Vérifications complémentaires :

```sh
cargo check --package librecalc-grapher
cargo clippy --package librecalc-grapher --no-deps -- -D warnings
make all BOOT=grapher
```

Le test d'émulation est ignoré proprement si l'émulateur N0120 n'est pas
installé à côté du dépôt. Un autre emplacement peut être fourni avec la
variable `EMULATOR`.

## Contraintes techniques

- L'application est `no_std` et doit rester légère pour le N0120.
- `numbers.rs`, `formula.rs` et `graph_math.rs` ne doivent pas dépendre de
  Graphite ni de l'ABI du système.
- Le nombre de fonctions et la longueur d'une expression sont volontairement
  limités dans `constants.rs`.
- Toute nouvelle règle numérique doit être ajoutée au harnais Rust avant de
  modifier l'interface qui l'utilise.
