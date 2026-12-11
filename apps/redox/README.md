# Application Redox

Cette application analyse et équilibre des équations chimiques, repère les
espèces spectatrices et affiche les couples ainsi que les demi-équations
d'oxydoréduction. Le moteur chimique est volontairement séparé de l'interface :
il peut ainsi être testé sur ordinateur avec exactement le même code que celui
embarqué sur la calculatrice.

## Organisation des fichiers

### Point d'entrée et interface

- `src/lib.rs` déclare les modules et enregistre l'application dans UnboundOS.
- `src/app.rs` contient l'état général de l'application et déclenche les
  nouveaux calculs après une modification.
- `src/editor.rs` gère le texte, le curseur, l'insertion et l'effacement au
  milieu d'une équation. Il construit aussi les espèces choisies dans la liste
  des éléments.
- `src/view.rs` affiche le champ d'édition, l'équation équilibrée, les couples,
  les demi-équations, les spectateurs et les messages d'erreur.
- `src/modals.rs` affiche la boîte à outils, la recherche d'éléments et le
  réglage d'un indice ou d'une charge.
- `src/presets.rs` regroupe les insertions fréquentes et les équations
  d'exemple proposées dans la boîte à outils.
- `src/elements.rs` contient les 118 symboles chimiques et les fonctions de
  recherche utilisées par le moteur et l'interface.
- `src/strings.rs` et `src/chemistry.rs` incluent les textes générés depuis les
  fichiers de langue du projet.

### Moteur chimique

- `src/normalize.rs` convertit les variantes saisies ou collées : flèches
  Unicode, signes moins, indices, exposants et point des hydrates.
- `src/equation.rs` sépare les deux côtés et distingue un `+` séparateur d'un
  `+` de charge, y compris sans espaces (`Fe2++MnO4-`).
- `src/formula.rs` lit les coefficients, éléments, groupes, hydrates, états
  physiques et charges de chaque espèce.
- `src/model.rs` définit les structures communes : espèce, équation, résultat
  et demi-équation.
- `src/fraction.rs` fournit l'arithmétique rationnelle exacte nécessaire à
  l'équilibrage.
- `src/balance.rs` construit la matrice de conservation des atomes et des
  charges, puis cherche les plus petits coefficients entiers positifs.
- `src/half_reaction.rs` associe deux espèces et équilibre leur demi-équation
  en milieu acide avec `H2O`, `H+` et `e-`.
- `src/analysis.rs` orchestre l'ensemble, retire les spectateurs et rassemble
  les résultats destinés à l'écran.
- `src/error.rs` énumère les erreurs précises du moteur sans dépendre de
  l'interface ni de la langue affichée.

## Chemin d'une saisie

1. `editor.rs` modifie la chaîne à la position du curseur.
2. `normalize.rs` harmonise sa notation.
3. `equation.rs` et `formula.rs` construisent les espèces chimiques.
4. `balance.rs` équilibre l'équation complète.
5. `analysis.rs` recherche les spectateurs et appelle `half_reaction.rs`.
6. `view.rs` affiche le résultat ou traduit l'erreur pour l'utilisateur.

## Tests

Les tests sont dans `tests/redox/` :

- `engine_harness.rs` compile directement les modules du moteur et vérifie les
  équations moléculaires, ioniques, compactes, Unicode, les hydrates, groupes,
  états physiques, spectateurs, demi-équations et saisies invalides ;
- `test_redox.py` lance ce moteur réel et contrôle que l'architecture reste
  modulaire et indépendante de l'interface ;
- `test_emulator.py` construit le firmware puis ouvre l'application, la boîte
  à outils et le sélecteur d'éléments dans l'émulateur N0120 sans affichage.

Pour lancer uniquement les tests Redox :

```sh
python3 -m unittest discover -s tests/redox -p 'test_*.py' -v
```

Pour vérifier aussi les avertissements Rust comme des erreurs :

```sh
cargo clippy --package librecalc-redox --no-deps -- -D warnings
```

Le test d'émulation est ignoré automatiquement si l'émulateur N0120 n'est pas
installé à côté du dépôt et si la variable `EMULATOR` n'est pas définie.
