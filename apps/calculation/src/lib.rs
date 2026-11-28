// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::boxed::Box;
use alloc::string::{String as AllocString, ToString};
use alloc::vec::Vec as AllocVec;
use core::fmt::Write;
use graphite_ui::{color::*, Align, Icon, Ui};
use heapless::{String, Vec};
use librecalc_abi::Key;
use librecalc_math::{
    self as math, AngleMode, ComplexFormat, EvalSettings, MathContext, MathErr, Scalar,
};

librecalc_abi::app!(
    "Calcul",
    main,
    graphite_ui::app_icon(Icon::Calculator, AMBER_600)
);

const MAX_EXPR: usize = 160;
const MAX_HISTORY: usize = 12;

struct CalcEntry {
    expr: AllocString,
    simplified_expr: AllocString,
    exact: AllocString,
    approx: AllocString,
    is_error: bool,
    scalar: Scalar,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Modal {
    None,
    ToolboxCategory,
    ToolboxItems(usize),
    Variables,
    Inspect(usize),
    Settings,
}

struct CalculatorApp {
    input: String<MAX_EXPR>,
    cursor: usize,
    history: AllocVec<CalcEntry>,
    selected_row: Option<usize>,
    settings: EvalSettings,
    modal: Modal,
    prev_keys: u64,
    _arena: Box<math::Arena>,
    math_ctx: MathContext,
}

const TOOLBOX_CATEGORIES: [&str; 5] = [
    "Analyse (d/dx, ∫, Σ, Π)",
    "Nombres complexes",
"Arithmétique & Dénombrement",
"Fonctions & Logarithmes",
"Calcul formel (CAS)",
];

const TOOLBOX_CAT_ITEMS: [&[(&str, &str, usize)]; 5] = [
    // (Libellé menu, Texte inséré, Décalage curseur vers la gauche après insertion)
    &[
        ("Dérivée d/dx(f, x)", "deriv(,x)", 3),
        ("Nombre dérivé f'(a)", "deriv(,x,)", 4),
        ("Intégrale ∫(f, x, a, b)", "int(,x,,)", 5),
        ("Somme Σ(f, n, a, b)", "sum(,n,,)", 5),
        ("Produit Π(f, n, a, b)", "prod(,n,,)", 5),
    ],
&[
    ("Module |z| : abs(z)", "abs()", 1),
    ("Argument arg(z)", "arg()", 1),
    ("Partie réelle Re(z)", "Re()", 1),
    ("Partie imaginaire Im(z)", "Im()", 1),
    ("Conjugué conj(z)", "conj()", 1),
],
&[
    ("PGCD(a, b)", "gcd(,)", 2),
    ("PPCM(a, b)", "lcm(,)", 2),
    ("Combinaison nCr(n, k)", "comb(,)", 2),
    ("Arrangement nPr(n, k)", "perm(,)", 2),
    ("Factorielle n!", "!", 0),
    ("Partie entière floor(x)", "floor()", 1),
    ("Plafond ceil(x)", "ceil()", 1),
],
&[
    ("Logarithme base b : logb(b, x)", "logb(,)", 2),
    ("Racine n-ième : root(n, x)", "root(,)", 2),
    ("Sinus hyperbolique sinh(x)", "sinh()", 1),
    ("Cosinus hyperbolique cosh(x)", "cosh()", 1),
    ("Tangente hyperbolique tanh(x)", "tanh()", 1),
    ("Valeur absolue abs(x)", "abs()", 1),
],
&[
    ("Simplifier simplify(expr)", "simplify()", 1),
    ("Développer expand(expr)", "expand()", 1),
    ("Factoriser factor(expr)", "factor()", 1),
    ("Résoudre solve(eq, x)", "solve(,x)", 3),
],
];

impl CalculatorApp {
    fn new() -> Self {
        let mut arena = Box::new(math::Arena::new());
        let arena_ptr: *mut math::Arena = &mut *arena;
        Self {
            input: String::new(),
            cursor: 0,
            history: AllocVec::new(),
            selected_row: None,
            settings: EvalSettings::default(),
            modal: Modal::None,
            prev_keys: 0,
            _arena: arena,
            math_ctx: MathContext {
                arena_ptr,
                vars: [Scalar::Rational(0, 1); 26],
                ans: Scalar::Rational(0, 1),
                cas_hook: None,
            },
        }
    }

    fn insert(&mut self, text: &str) {
        if self.selected_row.is_some() {
            self.selected_row = None;
        }
        if self.input.len() + text.len() > MAX_EXPR {
            return;
        }
        let mut next = String::<MAX_EXPR>::new();
        let _ = next.push_str(&self.input[..self.cursor]);
        let _ = next.push_str(text);
        let _ = next.push_str(&self.input[self.cursor..]);
        self.input = next;
        self.cursor += text.len();
    }

    fn backspace(&mut self) {
        if self.selected_row.is_some() {
            self.selected_row = None;
            return;
        }
        if self.cursor == 0 {
            return;
        }
        let prev = self.input[..self.cursor]
        .char_indices()
        .last()
        .map(|(idx, _)| idx)
        .unwrap_or(0);
        let mut next = String::<MAX_EXPR>::new();
        let _ = next.push_str(&self.input[..prev]);
        let _ = next.push_str(&self.input[self.cursor..]);
        self.input = next;
        self.cursor = prev;
    }

    fn move_left(&mut self) {
        if self.cursor > 0 {
            self.cursor = self.input[..self.cursor]
            .char_indices()
            .last()
            .map(|(idx, _)| idx)
            .unwrap_or(0);
        }
    }

    fn move_right(&mut self) {
        if self.cursor < self.input.len() {
            if let Some(ch) = self.input[self.cursor..].chars().next() {
                self.cursor += ch.len_utf8();
            }
        }
    }

    fn execute(&mut self) {
        // Si une ligne d'historique est sélectionnée, la recopier dans l'éditeur
        if let Some(idx) = self.selected_row {
            if let Some(item) = self.history.get(idx) {
                let mut copied = String::<MAX_EXPR>::new();
                let _ = copied.push_str(&item.expr);
                self.input = copied;
                self.cursor = self.input.len();
                self.selected_row = None;
            }
            return;
        }

        let trimmed = self.input.trim();
        if trimmed.is_empty() {
            return;
        }

        let expr_display = trimmed.to_string();

        // Détection d'affectation de variable : "expr -> A"
        let (eval_str, assign_var) = if let Some((lhs, rhs)) = trimmed.split_once("->") {
            let v = rhs.trim();
            if v.len() == 1 && v.as_bytes()[0].is_ascii_uppercase() {
                (lhs.trim(), Some(v))
            } else {
                (trimmed, None)
            }
        } else {
            (trimmed, None)
        };

        let mut simp_str = AllocString::new();
        let mut exact_str = AllocString::new();
        let mut approx_str = AllocString::new();
        let mut is_error = false;
        let mut final_scalar = Scalar::Undefined;

        // Commandes CAS explicites (expand / factor / solve) -> passerelle CAS / KhiCAS
        if eval_str.starts_with("expand(")
            || eval_str.starts_with("factor(")
            || eval_str.starts_with("solve(")
            {
                let mut cas_buf = [0u8; 64];
                match math::eval_cas_raw(&mut self.math_ctx, eval_str, &mut cas_buf) {
                    Ok(n) => {
                        let s = core::str::from_utf8(&cas_buf[..n]).unwrap_or("?");
                        exact_str.push_str(s);
                    }
                    Err(err) => {
                        is_error = true;
                        exact_str.push_str(err_label(err));
                    }
                }
            } else {
                // Pipeline standard : Parse -> Simplify -> Eval Exact & Approx via la bibliothèque partagée
                math::reset_arena(&mut self.math_ctx);
                match math::parse(&mut self.math_ctx, eval_str) {
                    Ok(ast) => {
                        let simp = math::simplify(&mut self.math_ctx, ast).unwrap_or(ast);
                        let mut fmt_buf = [0u8; 96];
                        let flen = math::format_expr(&self.math_ctx, simp, &mut fmt_buf);
                        if let Ok(s) = core::str::from_utf8(&fmt_buf[..flen]) {
                            simp_str.push_str(s);
                        }

                        match math::eval_exact(&self.math_ctx, simp, &self.settings) {
                            Ok(sc) => {
                                final_scalar = sc;
                                math::set_ans(&mut self.math_ctx, sc);
                                if let Some(vname) = assign_var {
                                    let _ = math::set_var(&mut self.math_ctx, vname, sc);
                                }

                                let mut b1 = [0u8; 64];
                                let n1 = math::format_scalar(&sc, &self.settings, true, &mut b1);
                                exact_str.push_str(core::str::from_utf8(&b1[..n1]).unwrap_or("?"));

                                // Si l'expression simplifiée reste symbolique (ex: 2*√(3) ou 2*x), l'afficher en exact
                                if !simp_str.is_empty()
                                    && simp_str.as_str() != exact_str.as_str()
                                    && (simp_str.contains('√') || simp_str.contains('π') || simp_str.contains('x'))
                                    {
                                        exact_str.clear();
                                        exact_str.push_str(&simp_str);
                                    }

                                    if let Ok(ap_sc) = math::eval_approx(&self.math_ctx, simp, &self.settings) {
                                        let mut b2 = [0u8; 48];
                                        let n2 = math::format_scalar(&ap_sc, &self.settings, false, &mut b2);
                                        approx_str.push_str(core::str::from_utf8(&b2[..n2]).unwrap_or(""));
                                    }
                            }
                            Err(MathErr::UndefinedSymbol) if !simp_str.is_empty() => {
                                // Expression symbolique pure (ex: deriv(x^3, x) -> 3*x^2)
                                exact_str.push_str(&simp_str);
                            }
                            Err(err) => {
                                is_error = true;
                                exact_str.push_str(err_label(err));
                            }
                        }
                    }
                    Err(err) => {
                        is_error = true;
                        exact_str.push_str(err_label(err));
                    }
                }
            }

            // Libérer la mémoire de l'arène entre deux calculs
            math::reset_arena(&mut self.math_ctx);

            if self.history.len() >= MAX_HISTORY {
                self.history.remove(0);
            }
            self.history.push(CalcEntry {
                expr: expr_display,
                simplified_expr: simp_str,
                exact: exact_str,
                approx: approx_str,
                is_error,
                scalar: final_scalar,
            });

            self.input.clear();
            self.cursor = 0;
    }

    fn handle_keys(&mut self) {
        let keys = librecalc_abi::keyboard_scan().unwrap_or(0);
        let pressed = keys & !self.prev_keys;
        self.prev_keys = keys;

        if pressed == 0 || self.modal != Modal::None {
            return;
        }

        let mods = librecalc_abi::modifiers().unwrap_or(0);
        let shift = (mods & 1) != 0;
        let alpha = (mods & 6) != 0;
        let hit = |k: Key| (pressed & (1u64 << (k as u8))) != 0;

        if hit(Key::Back) {
            if !self.input.is_empty() {
                self.input.clear();
                self.cursor = 0;
                self.selected_row = None;
            } else {
                let _ = librecalc_abi::exit(0);
            }
            return;
        }

        if hit(Key::Left) {
            if shift { self.cursor = 0; } else { self.move_left(); }
            return;
        }
        if hit(Key::Right) {
            if shift { self.cursor = self.input.len(); } else { self.move_right(); }
            return;
        }
        if hit(Key::Up) {
            if !self.history.is_empty() {
                self.selected_row = Some(match self.selected_row {
                    None => self.history.len() - 1,
                                         Some(i) => i.saturating_sub(1),
                });
            }
            return;
        }
        if hit(Key::Down) {
            if let Some(i) = self.selected_row {
                if i + 1 < self.history.len() {
                    self.selected_row = Some(i + 1);
                } else {
                    self.selected_row = None;
                }
            }
            return;
        }

        if hit(Key::OK) || hit(Key::EXE) {
            if let Some(idx) = self.selected_row {
                if hit(Key::OK) && !shift {
                    self.modal = Modal::Inspect(idx);
                    return;
                }
            }
            self.execute();
            return;
        }

        if !alpha {
            if hit(Key::Toolbox) {
                self.modal = Modal::ToolboxCategory;
                return;
            }
            if hit(Key::Var) {
                if shift {
                    self.insert("->");
                } else {
                    self.modal = Modal::Variables;
                }
                return;
            }
            if hit(Key::Backspace) {
                self.backspace();
                return;
            }
            if hit(Key::Ans) {
                self.insert("Ans");
                return;
            }
            if hit(Key::Sin) {
                self.insert(if shift { "asin(" } else { "sin(" });
                return;
            }
            if hit(Key::Cos) {
                self.insert(if shift { "acos(" } else { "cos(" });
                return;
            }
            if hit(Key::Tan) {
                self.insert(if shift { "atan(" } else { "tan(" });
                return;
            }
            if hit(Key::Ln) {
                self.insert(if shift { "exp(" } else { "ln(" });
                return;
            }
            if hit(Key::Log) {
                self.insert(if shift { "10^(" } else { "log(" });
                return;
            }
            if hit(Key::Sqrt) {
                self.insert(if shift { "^(1/" } else { "√(" });
                return;
            }
            if hit(Key::Square) {
                self.insert("^2");
                return;
            }
            if hit(Key::Exp) {
                self.insert(if shift { "i" } else { "e" });
                return;
            }
            if hit(Key::Pi) {
                self.insert("π");
                return;
            }
            if hit(Key::XNT) {
                if self.cursor > 0 && self.input.as_bytes()[self.cursor - 1] == b'x' {
                    self.backspace();
                    self.insert("n");
                } else if self.cursor > 0 && self.input.as_bytes()[self.cursor - 1] == b'n' {
                    self.backspace();
                    self.insert("t");
                } else {
                    self.insert("x");
                }
                return;
            }
            if self.input.is_empty()
                && (hit(Key::Plus)
                || hit(Key::Minus)
                || hit(Key::Multiplication)
                || hit(Key::Division)
                || hit(Key::Power))
                {
                    self.insert("Ans");
                }
        } else if hit(Key::Backspace) {
            self.backspace();
            return;
        }

        for bit in 0..64u8 {
            if (pressed & (1u64 << bit)) != 0 {
                if let Some(ch) = graphite_ui::character(bit, shift, alpha) {
                    let mut buf = [0u8; 4];
                    self.insert(ch.encode_utf8(&mut buf));
                }
            }
        }
    }
}

fn err_label(err: MathErr) -> &'static str {
    match err {
        MathErr::Ok => "",
        MathErr::Syntax => "Erreur de syntaxe",
        MathErr::UndefinedSymbol => "Symbole indéfini",
        MathErr::DomainError => "Erreur de domaine",
        MathErr::DimensionMismatch => "Dimension invalide",
        MathErr::SingularMatrix => "Matrice singulière",
        MathErr::OutOfMemory => "Mémoire saturée",
        MathErr::Overflow => "Dépassement capacité",
        MathErr::InvalidArgCount => "Arguments invalides",
    }
}

fn main() -> u32 {
    let mut app = Box::new(CalculatorApp::new());
    graphite_ui::run(|ui| render(ui, &mut app))
}

fn render(ui: &mut Ui, app: &mut CalculatorApp) {
    app.handle_keys();

    let mods = librecalc_abi::modifiers().unwrap_or(0);
    let mut status = String::<40>::new();
    let angle_str = match app.settings.angle {
        AngleMode::Rad => "RAD",
        AngleMode::Deg => "DEG",
        AngleMode::Grad => "GRAD",
    };
    let _ = write!(
        status,
        "Calcul  [{}]{}",
        angle_str,
        match (mods & 1 != 0, (mods >> 1) & 3) {
            (true, _) => "  SHIFT",
                   (_, 1) => "  alpha",
                   (_, 2) => "  ALPHA",
                   _ => "",
        }
    );
    ui.status_bar(&status);

    ui.column().grow(1).padding(6, 4).gap(4).show(|ui| {
        // Historique des calculs
        ui.column().scroll().grow(1).gap(4).show(|ui| {
            if app.history.is_empty() {
                ui.text("Calcul exact, complexes, dérivées, intégrales. [Toolbox] / [Var]");
            }
            for (idx, item) in app.history.iter().enumerate() {
                let sel = app.selected_row == Some(idx);
                let mut line = String::<192>::new();
                if sel {
                    let _ = line.push_str("> ");
                }
                let _ = write!(line, "{}  =  {}", item.expr, item.exact);
                if !item.is_error
                    && !item.approx.is_empty()
                    && item.approx.as_str() != item.exact.as_str()
                    {
                        let _ = write!(line, "  (≈ {})", item.approx);
                    }
                    ui.button(&line).on_click(|| {
                        app.selected_row = Some(idx);
                        app.modal = Modal::Inspect(idx);
                    });
            }
        });

        // Ligne d'édition + raccourcis Angle / Réglages
        ui.row().gap(4).align(Align::Center).show(|ui| {
            let mut prompt = String::<MAX_EXPR>::new();
            let _ = prompt.push_str(&app.input[..app.cursor]);
            let _ = prompt.push('|');
            let _ = prompt.push_str(&app.input[app.cursor..]);

            ui.column().grow(1).show(|ui| {
                ui.text(&prompt);
            });

            ui.button(angle_str).on_click(|| {
                app.settings.angle = match app.settings.angle {
                    AngleMode::Rad => AngleMode::Deg,
                    AngleMode::Deg => AngleMode::Grad,
                    AngleMode::Grad => AngleMode::Rad,
                };
            });

            ui.button("Cfg").on_click(|| {
                app.modal = Modal::Settings;
            });
        });
    });

    match app.modal {
        Modal::None => {}
        Modal::ToolboxCategory => {
            ui.menu("Boîte à outils", &TOOLBOX_CATEGORIES).on_change(|picked| {
                app.modal = match picked {
                    Some(cat) => Modal::ToolboxItems(cat),
                                                                     None => Modal::None,
                };
            });
        }
        Modal::ToolboxItems(cat) => {
            let items = TOOLBOX_CAT_ITEMS[cat];
            let mut labels = Vec::<&str, 8>::new();
            for &(lbl, _, _) in items {
                let _ = labels.push(lbl);
            }
            ui.menu(TOOLBOX_CATEGORIES[cat], &labels).on_change(|picked| {
                app.modal = Modal::None;
                if let Some(i) = picked {
                    let (_, snippet, back_steps) = items[i];
                    app.insert(snippet);
                    for _ in 0..back_steps {
                        app.move_left();
                    }
                }
            });
        }
        Modal::Variables => {
            let names = [
                "Ans", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M",
                "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
            ];
            ui.menu("Variables stockées", &names).on_change(|picked| {
                app.modal = Modal::None;
                if let Some(i) = picked {
                    app.insert(names[i]);
                }
            });
        }
        Modal::Settings => {
            let opts = [
                "Angle : Radians (RAD)",
                "Angle : Degrés (DEG)",
                "Angle : Grades (GRAD)",
                "Complexes : Cartésien (a+bi)",
                "Complexes : Polaire (r·e^iθ)",
            ];
            ui.menu("Réglages Calcul", &opts).on_change(|picked| {
                app.modal = Modal::None;
                match picked {
                    Some(0) => app.settings.angle = AngleMode::Rad,
                                                        Some(1) => app.settings.angle = AngleMode::Deg,
                                                        Some(2) => app.settings.angle = AngleMode::Grad,
                                                        Some(3) => app.settings.complex = ComplexFormat::Cartesian,
                                                        Some(4) => app.settings.complex = ComplexFormat::Polar,
                                                        _ => {}
                }
            });
        }
        Modal::Inspect(idx) => {
            if let Some(item) = app.history.get(idx) {
                let mut info = String::<256>::new();
                let _ = write!(info, "Calcul : {}\nExact : {}", item.expr, item.exact);
                if !item.approx.is_empty() {
                    let _ = write!(info, "\nDécimal : {}", item.approx);
                }
                if !item.simplified_expr.is_empty() && item.simplified_expr != item.exact {
                    let _ = write!(info, "\nForme réduite : {}", item.simplified_expr);
                }
                if let Scalar::Complex(_, _) = item.scalar {
                    let polar_cfg = EvalSettings {
                        angle: AngleMode::Rad,
                        complex: ComplexFormat::Polar,
                        precision: 6,
                    };
                    let mut pbuf = [0u8; 48];
                    let plen = math::format_scalar(&item.scalar, &polar_cfg, false, &mut pbuf);
                    if let Ok(pstr) = core::str::from_utf8(&pbuf[..plen]) {
                        let _ = write!(info, "\nPolaire : {}", pstr);
                    }
                }
                ui.dialog("Détails du résultat", &info, &["Fermer", "Réutiliser"])
                .on_change(|choice| {
                    app.modal = Modal::None;
                    if choice == 1 {
                        if let Some(it) = app.history.get(idx) {
                            let mut copied = String::<MAX_EXPR>::new();
                            let _ = copied.push_str(&it.exact);
                            app.input = copied;
                            app.cursor = app.input.len();
                            app.selected_row = None;
                        }
                    }
                });
            } else {
                app.modal = Modal::None;
            }
        }
    }
}

