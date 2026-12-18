# Protocole de validation de Calcul

Ce dossier valide l'application par couches. Un changement du moteur ou de
`apps/calculation` ne doit pas être accepté si une couche échoue.

## 1. Contrats rapides de l'application

```sh
python3 -m unittest tests.calculation.test_calculation -v
```

Ces tests couvrent l'historique, l'éditeur et les invariants de l'orchestration.
Ils vérifient notamment que les formes exacte et approchée sont calculées avant
que `Ans` ou une variable d'affectation ne soit modifiée.

## 2. Campagne arithmétique sur les vrais moteurs

```sh
python3 -m unittest tests.calculation.test_engine -v
```

Le lanceur exécute les tests Rust des moteurs de production :

- 200 475 opérations rationnelles natives, exactes et approchées, comparées à
  un oracle rationnel indépendant ;
- 16 575 expressions comparées entre l'oracle, le moteur natif et Eigenmath ;
- les séquences avec état, dont `7/8` puis `Ans*20` ;
- toutes les commandes symboliques exposées dans la boîte à outils.

Les cas sont exhaustifs sur des plages bornées et déterministes : un échec est
donc reproductible avec l'expression indiquée par le test.

## 3. Application complète dans l'émulateur N0120

Construire l'émulateur indiqué dans `AGENTS.md`, puis lancer :

```sh
python3 -m unittest tests.calculation.test_emulator -v
```

Le scénario de régression saisit réellement `7/8`, puis `Ans×20`, et compare la
zone de résultat à une saisie directe de `35/2`. Cela couvre le clavier, l'état de
l'application, les deux moteurs, le formatage et le rendu. Le test est ignoré si
l'émulateur n'est pas installé.

## 4. Validation complète

```sh
python3 -m unittest discover -s tests/calculation -p 'test_*.py' -v
cargo check --package librecalc-calculation
make all BOOT=calculation
```

Pour chaque nouvelle erreur de calcul, ajouter d'abord son expression minimale
au niveau moteur approprié. Si elle dépend de `Ans`, d'une variable, du clavier ou
de l'historique, ajouter aussi une séquence émulateur. Ne jamais remplacer une
comparaison mathématique par un simple test d'absence de plantage.
