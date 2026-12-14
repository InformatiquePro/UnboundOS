# Application Calcul

Ce dossier contient l'application de calcul d'UnboundOS. Elle gère la saisie
d'expressions mathématiques en deux dimensions, leur évaluation, l'historique
des calculs et l'affichage de représentations alternatives des résultats.

Le code est volontairement découpé en petits modules : chaque fichier couvre
une responsabilité précise et les interactions générales sont coordonnées par
`CalculatorApp`, dans `src/app.rs`.

## Organisation du dossier

```text
apps/calculation/
├── Cargo.toml
├── build.rs
├── README.md
└── src/
    ├── lib.rs
    ├── app.rs
    ├── input.rs
    ├── evaluation.rs
    ├── evaluation/
    │   ├── native.rs
    │   └── cas.rs
    ├── history.rs
    ├── formats.rs
    ├── view.rs
    ├── modals.rs
    ├── toolbox.rs
    ├── strings.rs
    ├── editor.rs
    └── editor/
        ├── model.rs
        ├── parse.rs
        └── layout.rs
```

## Rôle de chaque fichier

### Fichiers à la racine

| Fichier | Rôle |
| --- | --- |
| `Cargo.toml` | Déclare l'application, ses dépendances et la bibliothèque statique produite pour le firmware. |
| `build.rs` | Génère les textes traduits de l'application à partir des fichiers JSON du dossier `languages/`. |

### Cœur de l'application

| Fichier | Rôle |
| --- | --- |
| `src/lib.rs` | Point d'entrée de l'application. Déclare les modules, enregistre l'application et son icône auprès d'UnboundOS, puis lance l'interface Graphite. |
| `src/app.rs` | État central de la calculatrice. Coordonne l'éditeur, l'historique, les fenêtres, l'exécution des calculs et la réutilisation d'une expression ou d'un résultat. |
| `src/input.rs` | Traduit les touches physiques en actions : saisie, déplacement du curseur, navigation dans l'historique, validation et ouverture des outils. |
| `src/evaluation.rs` | Coordonne un calcul, initialise les réglages, sépare les affectations et rassemble le résultat final. |
| `src/evaluation/native.rs` | Utilise le moteur natif pour les calculs numériques rapides, les résultats exacts simples et les approximations. Rejette aussi les résultats indéfinis ou non finis. |
| `src/evaluation/cas.rs` | Route les commandes symboliques vers Eigenmath, récupère les résultats CAS et synchronise `Ans` ainsi que les variables affectées. |
| `src/history.rs` | Définit les données d'une ligne d'historique et la sélection de sa partie gauche, de son résultat ou du bouton `...`. |
| `src/formats.rs` | Produit les représentations décimale, hexadécimale, binaire et en facteurs premiers lorsqu'elles sont disponibles. |

### Affichage et fenêtres

| Fichier | Rôle |
| --- | --- |
| `src/view.rs` | Dessine la barre d'état, les cartes de l'historique, la sélection courante et la zone de saisie. |
| `src/modals.rs` | Dessine et contrôle les fenêtres superposées : boîte à outils, variables et détails des formats d'un résultat. |
| `src/toolbox.rs` | Contient les expressions insérées par la boîte à outils ainsi que la position finale souhaitée du curseur. |
| `src/strings.rs` | Expose les traductions générées par `build.rs` et vérifie que les libellés de la boîte à outils correspondent bien à ses entrées. |

### Éditeur mathématique

| Fichier | Rôle |
| --- | --- |
| `src/editor.rs` | Façade de l'éditeur. Regroupe ses sous-modules et réexporte leurs principaux types. |
| `src/editor/model.rs` | Modèle de l'expression et du curseur. Gère l'insertion, la suppression, les structures comme les fractions et puissances, ainsi que la conversion en texte. |
| `src/editor/parse.rs` | Transforme une expression textuelle en arbre mathématique éditable en deux dimensions. |
| `src/editor/layout.rs` | Transforme l'arbre mathématique en instructions de dessin pour Graphite : positions, fractions, exposants, racines et parenthèses. |

## Circulation des données

Le fonctionnement général suit ce chemin :

```text
Touches du clavier
       │
       ▼
   input.rs ─────► app.rs ─────► editor/
                      │
                      ▼
                evaluation.rs
                 │          │
                 ▼          ▼
            native.rs     cas.rs ───► Eigenmath
                 │          │
                 └────┬─────┘
                      ▼
                 history.rs ───► view.rs
                      │
                      └────────► formats.rs ───► modals.rs
```

1. `input.rs` reçoit une touche et demande une action à `CalculatorApp`.
2. `app.rs` modifie l'expression dans l'éditeur ou lance son évaluation.
3. `evaluation.rs` choisit le moteur natif, Eigenmath, ou les deux. Le résultat
   exact du CAS est conservé lorsqu'il apporte plus d'information.
4. Le calcul est ajouté aux structures définies dans `history.rs`.
5. `view.rs` dessine l'historique et l'expression en cours.
6. Si l'utilisateur ouvre `...`, `formats.rs` prépare les formats disponibles
   et `modals.rs` les affiche.

## Navigation dans la calculatrice

- `EXE` évalue l'expression en cours.
- La touche `×10ˣ` insère `×10` suivi d'une puissance et place directement le
  curseur dans l'exposant. Il est donc possible de saisir immédiatement `1`,
  `-1` ou toute autre puissance.
- `Haut` et `Bas` permettent d'entrer dans l'historique et de changer de ligne.
- `Gauche` et `Droite` sélectionnent successivement l'expression saisie, son
  résultat et le bouton `...` lorsqu'il est disponible.
- `OK` sur une expression ou un résultat le réinsère dans la zone de saisie.
- `OK` sur `...` ouvre les représentations alternatives du résultat.
- `Toolbox` ouvre les fonctions classées par catégorie. Les listes longues
  défilent avec `Haut` et `Bas`, tout en gardant leur titre visible.
- Dans une catégorie de la boîte à outils, `Retour` revient à la liste des
  catégories. Un second `Retour` ferme la boîte à outils.
- `Retour` ferme d'abord une fenêtre ouverte ou quitte la sélection de
  l'historique avant de revenir au comportement normal de l'application.

Les formats hexadécimal, binaire et facteurs premiers demandent un résultat
entier exact. La décomposition en facteurs premiers est volontairement limitée
aux valeurs inférieures à `10^12` afin de conserver une réponse rapide sur la
calculatrice.

## Calcul symbolique et fonctions avancées

Eigenmath fournit la partie CAS. La boîte à outils expose notamment :

- les dérivées, dérivées d'ordre supérieur, intégrales, sommes, produits et
  développements de Taylor ;
- `simplify`, `expand`, `factor`, `solve`, `roots`, `nroots`, `subst`,
  `rationalize`, `numerator`, `denominator` et `float` ;
- les nombres complexes sous formes cartésienne, polaire et exponentielle ;
- les déterminants, inverses, transposées, traces, produits scalaire,
  vectoriel, de Hadamard et extérieur, vecteurs propres, mineurs, matrices
  identité et matrices nulles.

Pour une matrice `M`, `dim(M,1)` donne le nombre de lignes et `dim(M,2)` le
nombre de colonnes. Eigenmath emploie le nom `rank` pour le nombre de dimensions
d'un tenseur, et non pour le rang algébrique d'une matrice ; cette commande
n'est donc volontairement pas présentée sous un libellé trompeur.

Une nouvelle fonction symbolique suit généralement trois étapes : traduction
de la syntaxe dans `math/eigenmath/src/syntax.rs`, routage éventuel dans
`src/evaluation/cas.rs`, puis ajout du modèle d'insertion et de ses traductions
dans la boîte à outils.

## Où effectuer une modification ?

| Besoin | Fichier principal |
| --- | --- |
| Ajouter ou modifier une touche | `src/input.rs` |
| Modifier une action générale de la calculatrice | `src/app.rs` |
| Changer l'orchestration d'un calcul | `src/evaluation.rs` |
| Changer l'évaluation numérique native | `src/evaluation/native.rs` |
| Changer le routage ou le résultat CAS | `src/evaluation/cas.rs` et `math/eigenmath/` |
| Modifier les données conservées dans l'historique | `src/history.rs` |
| Ajouter une représentation alternative | `src/formats.rs`, puis `src/modals.rs` pour son affichage |
| Modifier l'apparence générale | `src/view.rs` |
| Modifier le rendu des fractions, puissances ou racines | `src/editor/layout.rs` |
| Modifier la saisie ou les déplacements dans une expression | `src/editor/model.rs` |
| Ajouter une entrée à la boîte à outils | `src/toolbox.rs` et les traductions correspondantes |
| Modifier un texte visible | `languages/fr.json`, `languages/en.json` et `languages/nl.json` |

Lors de l'ajout d'une entrée dans la boîte à outils, les tableaux de libellés
des différentes langues doivent conserver le même ordre et le même nombre
d'éléments que `toolbox::SNIPPETS`. Une vérification à la compilation signale
une éventuelle différence.

## Tests

Les tests propres à cette application se trouvent dans `tests/calculation/`.

Pour lancer les tests Python :

```sh
python3 -m unittest discover -s tests/calculation -p 'test_*.py' -v
```

Pour vérifier que l'application compile seule :

```sh
cargo check --package librecalc-calculation
```

Pour reconstruire le firmware en démarrant directement sur l'application :

```sh
make all BOOT=calculation
```

`tests/calculation/test_calculation.py` vérifie les comportements et les
contrats importants du code. `tests/calculation/test_engine.py` exécute les
vrais moteurs natif et Eigenmath sur l'ordinateur : les résultats attendus des
commandes de la boîte à outils sont donc calculés par le code de production,
et non réimplémentés en Python. Les tests Eigenmath utilisent un seul fil car
le moteur conserve un état global.

`tests/calculation/test_emulator.py` construit le firmware puis vérifie sur
l'émulateur N0120 la saisie scientifique, l'historique et la navigation dans
une longue catégorie de la boîte à outils. Il est ignoré proprement si
l'émulateur n'est pas installé.

Les tests Rust peuvent aussi être lancés séparément sur la machine hôte :

```sh
cargo test -p librecalc-math --target "$(rustc -vV | sed -n 's/^host: //p')" -- --test-threads=1
cargo test -p librecalc-eigenmath --target "$(rustc -vV | sed -n 's/^host: //p')" -- --test-threads=1
```

## Contraintes à garder en tête

- L'application fonctionne en environnement `no_std` sur une machine disposant
  de peu de mémoire : éviter les allocations ou copies inutiles.
- La taille maximale des expressions et le nombre de lignes d'historique sont
  définis dans `src/app.rs`.
- L'évaluateur possède un contexte contenant des références internes. Son
  emplacement en mémoire doit rester stable après sa création.
- Utiliser `...` plutôt que le caractère typographique `…` dans l'interface :
  ce dernier n'est pas présent dans la police actuelle du firmware.
