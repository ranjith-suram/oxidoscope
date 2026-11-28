//! Lowering one function body to a flowchart.
//!
//! Each lowering step takes the *pending* edges that lead into it (sources whose target is
//! not known yet) and returns the pending edges that leave it. Creating a node connects the
//! incoming pending edges to it. An empty result means the code diverges (`return`, `break`,
//! `panic!`, …).

use std::collections::{BTreeSet, HashMap, HashSet};

use oxidoscope_ir::{
    Badge, Edge, EdgeKind, Graph, Group, GroupId, Node, NodeId, NodeKind, Note, Severity, ViewKind,
};
use ra_ap_syntax::{
    AstNode, SyntaxKind, SyntaxNode, TextSize,
    ast::{self, HasLoopBody, HasName},
};

use super::Rules;
use super::effects::{self, Effects, PANIC_MACROS};
use super::label::{self, normalize, truncate};
use crate::line_index::LineIndex;

#[derive(Debug, Clone)]
struct Pending {
    from: NodeId,
    label: Option<String>,
    kind: EdgeKind,
}

impl Pending {
    fn flow(from: &NodeId, label: Option<&str>) -> Self {
        Self {
            from: from.clone(),
            label: label.map(str::to_owned),
            kind: EdgeKind::ControlFlow,
        }
    }
}

/// Adds `what` to a pending edge's label: `yes` + `break` → `yes, break`.
fn tag(mut preds: Vec<Pending>, what: &str) -> Vec<Pending> {
    for p in &mut preds {
        p.label = Some(match p.label.take() {
            Some(l) => format!("{l}, {what}"),
            None => what.to_owned(),
        });
    }
    preds
}

struct LoopCtx {
    label: Option<String>,
    /// `None` for labeled blocks, which can be broken out of but not continued.
    head: Option<NodeId>,
    breaks: Vec<Pending>,
}

/// One merged C1 block: the statement labels it lists.
struct Lines {
    labels: Vec<String>,
    full: Vec<String>,
}

pub(crate) struct Builder<'a> {
    text: &'a str,
    graph: Graph,
    index: &'a LineIndex<'a>,
    rules: Rules,
    root: String,
    path: Vec<String>,
    counters: HashMap<String, usize>,
    groups: Vec<GroupId>,
    loops: Vec<LoopCtx>,
    depth: usize,
    edges: HashSet<(NodeId, NodeId, EdgeKind, Option<String>)>,
    exit: NodeId,
    error_exit: NodeId,
    panic: NodeId,
    used_terminals: BTreeSet<NodeKind>,
    /// The last plain statement node, which the next one may merge into (C1).
    last_simple: Option<NodeId>,
    lines: HashMap<NodeId, Lines>,
    unknown_macros: BTreeSet<String>,
}

impl<'a> Builder<'a> {
    pub(crate) fn new(text: &'a str, index: &'a LineIndex<'a>, rules: Rules, name: &str) -> Self {
        let root = format!("fn:{name}");
        Self {
            text,
            graph: Graph::new(ViewKind::Flowchart),
            index,
            rules,
            exit: NodeId(format!("{root}/exit")),
            error_exit: NodeId(format!("{root}/error")),
            panic: NodeId(format!("{root}/panic")),
            root,
            path: Vec::new(),
            counters: HashMap::new(),
            groups: Vec::new(),
            loops: Vec::new(),
            depth: 0,
            edges: HashSet::new(),
            used_terminals: BTreeSet::new(),
            last_simple: None,
            lines: HashMap::new(),
            unknown_macros: BTreeSet::new(),
        }
    }

    pub(crate) fn function(mut self, f: &ast::Fn) -> Graph {
        let name = f
            .name()
            .map_or_else(|| "<missing>".to_owned(), |n| n.text().to_string());
        let body = f.syntax().children().find_map(ast::BlockExpr::cast);
        let signature_end = body.as_ref().map_or(f.syntax().text_range().end(), |b| {
            b.syntax().text_range().start()
        });
        // Skip attributes and doc comments: the signature starts at `pub`/`async`/`fn`.
        let start = f
            .syntax()
            .children_with_tokens()
            .find(|c| {
                !matches!(
                    c.kind(),
                    SyntaxKind::ATTR | SyntaxKind::COMMENT | SyntaxKind::WHITESPACE
                )
            })
            .map_or(f.syntax().text_range().start(), |c| c.text_range().start());
        let signature = normalize(&self.text[usize::from(start)..usize::from(signature_end)]);

        let entry = NodeId(format!("{}/entry", self.root));
        let mut badges = Vec::new();
        if f.async_token().is_some() {
            badges.push(Badge::Async);
        }
        if f.unsafe_token().is_some() {
            badges.push(Badge::Unsafe);
        }
        if f.const_token().is_some() {
            badges.push(Badge::Const);
        }
        self.graph.nodes.push(Node {
            id: entry.clone(),
            kind: NodeKind::Entry,
            label: name,
            detail: Some(signature),
            range: Some(self.range(start, signature_end)),
            group: None,
            badges,
        });

        let returns_value = f.ret_type().is_some();
        let mut preds = vec![Pending::flow(&entry, None)];
        if let Some(body) = body {
            preds = self.block(&body, preds);
        }
        self.connect(preds, &self.exit.clone());
        self.finish(returns_value)
    }

    fn finish(mut self, returns_value: bool) -> Graph {
        let terminals = [
            (
                NodeKind::Exit,
                self.exit.clone(),
                if returns_value { "return" } else { "end" },
            ),
            (
                NodeKind::ErrorExit,
                self.error_exit.clone(),
                "early return (?)",
            ),
            (NodeKind::Panic, self.panic.clone(), "panic"),
        ];
        for (kind, id, label) in terminals {
            if self.used_terminals.contains(&kind) {
                self.graph.nodes.push(Node {
                    id,
                    kind,
                    label: label.to_owned(),
                    detail: None,
                    range: None,
                    group: None,
                    badges: Vec::new(),
                });
            }
        }
        for (id, lines) in &self.lines {
            if lines.labels.len() < 2 {
                continue;
            }
            let node = self
                .graph
                .nodes
                .iter_mut()
                .find(|n| n.id == *id)
                .expect("merged node exists");
            let shown = &lines.labels[..lines.labels.len().min(4)];
            let mut label = shown.join("\n");
            if lines.labels.len() > 4 {
                label.push_str(&format!("\n+{} more", lines.labels.len() - 4));
            }
            node.label = label;
            node.detail = Some(lines.full.join("\n"));
        }
        if !self.unknown_macros.is_empty() {
            let names: Vec<_> = self.unknown_macros.iter().map(String::as_str).collect();
            self.graph.notes.push(Note {
                severity: Severity::Info,
                message: format!(
                    "macro bodies are not analyzed, so control flow inside them is not shown: {}",
                    names.join(", ")
                ),
            });
        }
        self.graph
    }

    // -----------------------------------------------------------------------------------------
    // Graph primitives

    fn range(&self, start: TextSize, end: TextSize) -> oxidoscope_ir::Range {
        self.index.range(start.into(), end.into())
    }

    fn id(&mut self, tag: &str) -> NodeId {
        let mut prefix = self.root.clone();
        for segment in &self.path {
            prefix.push('/');
            prefix.push_str(segment);
        }
        let n = self.counters.entry(format!("{prefix}/{tag}")).or_insert(0);
        let id = format!("{prefix}/{tag}{n}");
        *n += 1;
        NodeId(id)
    }

    /// Runs `f` with an extra ID path segment (`for0.body`, `match1.arm2`).
    fn scoped<T>(&mut self, owner: &NodeId, part: &str, f: impl FnOnce(&mut Self) -> T) -> T {
        let last = owner.0.rsplit('/').next().unwrap_or_default();
        self.path.push(format!("{last}.{part}"));
        let out = f(self);
        self.path.pop();
        out
    }

    fn edge(&mut self, from: &NodeId, to: &NodeId, kind: EdgeKind, label: Option<String>) {
        if self
            .edges
            .insert((from.clone(), to.clone(), kind, label.clone()))
        {
            self.graph.edges.push(Edge {
                from: from.clone(),
                to: to.clone(),
                kind,
                label,
            });
        }
        for (terminal, k) in [
            (&self.exit, NodeKind::Exit),
            (&self.error_exit, NodeKind::ErrorExit),
            (&self.panic, NodeKind::Panic),
        ] {
            if to == terminal {
                self.used_terminals.insert(k);
            }
        }
    }

    fn connect(&mut self, preds: Vec<Pending>, to: &NodeId) {
        for p in preds {
            self.edge(&p.from, to, p.kind, p.label);
        }
    }

    fn node(
        &mut self,
        kind: NodeKind,
        tag: &str,
        full: &str,
        range: (TextSize, TextSize),
        preds: Vec<Pending>,
    ) -> NodeId {
        let id = self.id(tag);
        let (label, detail) = truncate(full);
        self.graph.nodes.push(Node {
            id: id.clone(),
            kind,
            label,
            detail,
            range: Some(self.range(range.0, range.1)),
            group: self.groups.last().cloned(),
            badges: Vec::new(),
        });
        self.connect(preds, &id);
        self.last_simple = None;
        id
    }

    fn push_group(&mut self, id: &NodeId, kind: NodeKind, full: &str) {
        let (label, _) = truncate(full);
        self.graph.groups.push(Group {
            id: GroupId(id.0.clone()),
            kind: Some(kind),
            label,
            parent: self.groups.last().cloned(),
        });
        self.groups.push(GroupId(id.0.clone()));
        self.last_simple = None;
    }

    fn pop_group(&mut self) {
        self.groups.pop();
        self.last_simple = None;
    }

    /// Edges for effects that are not drawn as structure: `?`, buried `return`/`break`/
    /// `continue`, and badges for panics and awaits.
    fn apply_effects(&mut self, id: &NodeId, fx: &Effects) {
        if fx.tries {
            self.edge(
                id,
                &self.error_exit.clone(),
                EdgeKind::ErrorFlow,
                Some("?".into()),
            );
        }
        if fx.returns {
            self.edge(
                id,
                &self.exit.clone(),
                EdgeKind::ControlFlow,
                Some("return".into()),
            );
        }
        for target in &fx.breaks {
            if let Some(ctx) = self.find_loop(target.as_deref()) {
                let pending = Pending::flow(id, Some("break"));
                if !ctx.breaks.iter().any(|p| p.from == *id) {
                    ctx.breaks.push(pending);
                }
            }
        }
        for target in &fx.continues {
            if let Some(head) = self
                .find_loop(target.as_deref())
                .and_then(|ctx| ctx.head.clone())
            {
                self.edge(id, &head, EdgeKind::LoopBack, Some("continue".into()));
            }
        }
        let node = self.graph.nodes.iter_mut().rev().find(|n| n.id == *id);
        if let Some(node) = node {
            if fx.panics && !node.badges.contains(&Badge::Panic) {
                node.badges.push(Badge::Panic);
            }
            if fx.awaits && !node.badges.contains(&Badge::Await) {
                node.badges.push(Badge::Await);
            }
            if fx.awaits && node.kind == NodeKind::Stmt {
                node.kind = NodeKind::Await;
            }
        }
        self.unknown_macros
            .extend(fx.unknown_macros.iter().cloned());
    }

    /// The loop (or labeled block) a `break`/`continue` targets: by label, or the innermost
    /// loop when unlabeled (labeled blocks are only reachable by label).
    fn find_loop(&mut self, label: Option<&str>) -> Option<&mut LoopCtx> {
        self.loops.iter_mut().rev().find(|ctx| match label {
            Some(l) => ctx.label.as_deref() == Some(l),
            None => ctx.head.is_some(),
        })
    }

    /// A plain statement: one node (or one more line in the previous node, under C1).
    fn simple(&mut self, syntax: &SyntaxNode, full: String, preds: Vec<Pending>) -> Vec<Pending> {
        let fx = effects::scan([syntax]);
        let range = syntax.text_range();

        if let Some(max) = self.rules.merge_linear
            && let Some(last) = self.last_simple.clone()
            && self.lines.get(&last).is_some_and(|l| l.labels.len() < max)
            && let [p] = preds.as_slice()
            && p.from == last
            && p.label.is_none()
            && p.kind == EdgeKind::ControlFlow
        {
            let end = self.range(range.start(), range.end()).end;
            let lines = self.lines.entry(last.clone()).or_insert_with(|| Lines {
                labels: Vec::new(),
                full: Vec::new(),
            });
            lines.labels.push(truncate(&full).0);
            lines.full.push(full);
            if let Some(node) = self.graph.nodes.iter_mut().rev().find(|n| n.id == last)
                && let Some(r) = &mut node.range
            {
                r.end = end;
            }
            self.apply_effects(&last, &fx);
            return preds;
        }

        let id = self.node(
            NodeKind::Stmt,
            "stmt",
            &full,
            (range.start(), range.end()),
            preds,
        );
        self.lines.insert(
            id.clone(),
            Lines {
                labels: vec![truncate(&full).0],
                full: vec![full],
            },
        );
        self.apply_effects(&id, &fx);
        self.last_simple = Some(id.clone());
        vec![Pending::flow(&id, None)]
    }

    /// C5: at or beyond the depth limit, a control-flow construct becomes one opaque node.
    fn too_deep(&self) -> bool {
        self.rules.max_depth.is_some_and(|d| self.depth >= d)
    }

    fn collapsed(
        &mut self,
        syntax: &SyntaxNode,
        header: String,
        preds: Vec<Pending>,
    ) -> Vec<Pending> {
        let fx = effects::scan([syntax]);
        let range = syntax.text_range();
        let id = self.node(
            NodeKind::Stmt,
            "collapsed",
            &format!("{header} {{ … }}"),
            (range.start(), range.end()),
            preds,
        );
        if let Some(node) = self.graph.nodes.last_mut() {
            node.detail = Some(normalize(&syntax.to_string()));
        }
        self.apply_effects(&id, &fx);
        vec![Pending::flow(&id, None)]
    }

    // -----------------------------------------------------------------------------------------
    // Lowering

    fn block(&mut self, block: &ast::BlockExpr, preds: Vec<Pending>) -> Vec<Pending> {
        let Some(list) = block.stmt_list() else {
            return preds;
        };
        let mut preds = preds;
        for stmt in list.statements() {
            preds = self.stmt(&stmt, preds);
        }
        if let Some(tail) = list.tail_expr() {
            preds = self.expr(&tail, preds);
        }
        preds
    }

    fn stmt(&mut self, stmt: &ast::Stmt, preds: Vec<Pending>) -> Vec<Pending> {
        match stmt {
            // A statement-position macro call can parse as an item.
            ast::Stmt::Item(ast::Item::MacroCall(m)) => {
                self.simple(m.syntax(), label::source(m.syntax()), preds)
            }
            // Nested items are not part of this function's flow.
            ast::Stmt::Item(_) => preds,
            ast::Stmt::ExprStmt(e) => match e.expr() {
                Some(expr) => self.expr(&expr, preds),
                None => preds,
            },
            ast::Stmt::LetStmt(l) => self.let_stmt(l, preds),
        }
    }

    fn let_stmt(&mut self, l: &ast::LetStmt, preds: Vec<Pending>) -> Vec<Pending> {
        if let Some(let_else) = l.let_else() {
            let full = label::let_stmt(l);
            let range = l.syntax().text_range();
            let end = let_else
                .else_token()
                .map_or(range.end(), |t| t.text_range().start());
            let id = self.node(NodeKind::Branch, "let", &full, (range.start(), end), preds);
            if let Some(init) = l.initializer() {
                let fx = effects::scan([init.syntax()]);
                self.apply_effects(&id, &fx);
            }
            let mut out = vec![Pending::flow(&id, Some("matches"))];
            if let Some(block) = let_else.block_expr() {
                self.depth += 1;
                let rest = self.scoped(&id, "else", |s| {
                    s.block(&block, vec![Pending::flow(&id, Some("else"))])
                });
                self.depth -= 1;
                out.extend(rest);
            }
            return out;
        }
        match l.initializer() {
            // C7: a branch that only picks a value reads better as one statement.
            Some(init)
                if self.rules.fold_values
                    && matches!(init, ast::Expr::IfExpr(_) | ast::Expr::MatchExpr(_))
                    && picks_value(&init) =>
            {
                let pat = l
                    .pat()
                    .map_or_else(|| "_".to_owned(), |p| label::source(p.syntax()));
                let folded = format!("let {pat} = {} {{ … }}", header(&init));
                let preds = self.simple(l.syntax(), folded, preds);
                if let Some(node) = self
                    .graph
                    .nodes
                    .iter_mut()
                    .rev()
                    .find(|n| n.id == preds[0].from)
                {
                    node.detail
                        .get_or_insert_with(|| normalize(&l.syntax().to_string()));
                }
                preds
            }
            Some(init) if is_control_flow(&init) && !self.too_deep() => {
                let preds = self.expr(&init, preds);
                if preds.is_empty() {
                    return preds;
                }
                let pat = l
                    .pat()
                    .map_or_else(|| "_".to_owned(), |p| label::source(p.syntax()));
                let range = l.syntax().text_range();
                let id = self.node(
                    NodeKind::Stmt,
                    "stmt",
                    &format!("let {pat} = (result)"),
                    (range.start(), range.end()),
                    preds,
                );
                self.last_simple = Some(id.clone());
                self.lines.insert(
                    id.clone(),
                    Lines {
                        labels: vec![format!("let {pat} = (result)")],
                        full: vec![format!("let {pat} = (result)")],
                    },
                );
                vec![Pending::flow(&id, None)]
            }
            _ => self.simple(l.syntax(), label::let_stmt(l), preds),
        }
    }

    fn expr(&mut self, expr: &ast::Expr, preds: Vec<Pending>) -> Vec<Pending> {
        // C5 folds branches and loops; plain and `unsafe` blocks are not nesting by themselves.
        if is_control_flow(expr) && !matches!(expr, ast::Expr::BlockExpr(_)) && self.too_deep() {
            let header = header(expr);
            return self.collapsed(expr.syntax(), header, preds);
        }
        match expr {
            ast::Expr::IfExpr(e) => self.if_expr(e, preds),
            ast::Expr::MatchExpr(e) => self.match_expr(e, preds),
            ast::Expr::LoopExpr(e) => {
                let header = "loop".to_owned();
                self.looping(
                    e.syntax(),
                    e.loop_token(),
                    None,
                    header,
                    None,
                    e.loop_body(),
                    e.label(),
                    preds,
                )
            }
            ast::Expr::WhileExpr(e) => {
                let cond = e.condition();
                let header = format!(
                    "while {}",
                    cond.as_ref().map_or_else(String::new, label::expr)
                );
                let exit_label = if cond.as_ref().is_some_and(has_let) {
                    "else"
                } else {
                    "no"
                };
                self.looping(
                    e.syntax(),
                    e.while_token(),
                    cond.map(|c| c.syntax().clone()),
                    header,
                    Some(exit_label),
                    e.loop_body(),
                    e.label(),
                    preds,
                )
            }
            ast::Expr::ForExpr(e) => {
                let pat = e
                    .pat()
                    .map_or_else(String::new, |p| label::source(p.syntax()));
                let iterable = e.iterable();
                let header = format!(
                    "for {pat} in {}",
                    iterable.as_ref().map_or_else(String::new, label::expr)
                );
                self.looping(
                    e.syntax(),
                    e.for_token(),
                    iterable.map(|i| i.syntax().clone()),
                    header,
                    Some("done"),
                    e.loop_body(),
                    e.label(),
                    preds,
                )
            }
            ast::Expr::BlockExpr(b) => self.block_expr(b, preds),
            ast::Expr::ParenExpr(p) => match p.expr() {
                Some(inner) if is_control_flow(&inner) => self.expr(&inner, preds),
                _ => self.simple(expr.syntax(), label::expr(expr), preds),
            },
            ast::Expr::ReturnExpr(r) => self.return_expr(r, preds),
            ast::Expr::BreakExpr(b) => self.break_expr(b, preds),
            ast::Expr::ContinueExpr(c) => {
                let target = c.lifetime().map(|l| l.text().to_owned());
                if let Some(head) = self
                    .find_loop(target.as_deref())
                    .and_then(|ctx| ctx.head.clone())
                {
                    for p in tag(preds, "continue") {
                        self.edge(&p.from, &head, EdgeKind::LoopBack, p.label);
                    }
                }
                Vec::new()
            }
            ast::Expr::MacroExpr(m) if is_panic_macro(m) => {
                let range = expr.syntax().text_range();
                let id = self.node(
                    NodeKind::Stmt,
                    "panic",
                    &label::expr(expr),
                    (range.start(), range.end()),
                    preds,
                );
                let fx = effects::scan([expr.syntax()]);
                self.apply_effects(&id, &fx);
                self.edge(&id, &self.panic.clone(), EdgeKind::ControlFlow, None);
                Vec::new()
            }
            _ => self.simple(expr.syntax(), label::expr(expr), preds),
        }
    }

    fn block_expr(&mut self, b: &ast::BlockExpr, preds: Vec<Pending>) -> Vec<Pending> {
        if b.async_token().is_some()
            || b.const_token().is_some()
            || b.gen_token().is_some()
            || b.try_block_modifier().is_some()
        {
            return self.simple(b.syntax(), label::source(b.syntax()), preds);
        }
        if b.unsafe_token().is_some() {
            let id = self.id("unsafe");
            self.push_group(&id, NodeKind::UnsafeBlock, "unsafe");
            let out = self.scoped(&id, "body", |s| s.block(b, preds));
            self.pop_group();
            return out;
        }
        if let Some(lifetime) = b.label().and_then(|l| l.lifetime()) {
            self.loops.push(LoopCtx {
                label: Some(lifetime.text().to_owned()),
                head: None,
                breaks: Vec::new(),
            });
            let mut out = self.block(b, preds);
            let ctx = self.loops.pop().expect("pushed above");
            out.extend(ctx.breaks);
            return out;
        }
        self.block(b, preds)
    }

    fn return_expr(&mut self, r: &ast::ReturnExpr, preds: Vec<Pending>) -> Vec<Pending> {
        let exit = self.exit.clone();
        match r.expr() {
            Some(value) => {
                let range = r.syntax().text_range();
                let id = self.node(
                    NodeKind::Stmt,
                    "ret",
                    &format!("return {}", label::expr(&value)),
                    (range.start(), range.end()),
                    preds,
                );
                let fx = effects::scan([value.syntax()]);
                self.apply_effects(&id, &fx);
                self.edge(&id, &exit, EdgeKind::ControlFlow, None);
            }
            None => {
                for p in tag(preds, "return") {
                    self.edge(&p.from, &exit, p.kind, p.label);
                }
            }
        }
        Vec::new()
    }

    fn break_expr(&mut self, b: &ast::BreakExpr, preds: Vec<Pending>) -> Vec<Pending> {
        let target = b.lifetime().map(|l| l.text().to_owned());
        let pending = match b.expr() {
            Some(value) => {
                let range = b.syntax().text_range();
                let id = self.node(
                    NodeKind::Stmt,
                    "brk",
                    &format!("break {}", label::expr(&value)),
                    (range.start(), range.end()),
                    preds,
                );
                let fx = effects::scan([value.syntax()]);
                self.apply_effects(&id, &fx);
                vec![Pending::flow(&id, Some("break"))]
            }
            None => tag(preds, "break"),
        };
        if let Some(ctx) = self.find_loop(target.as_deref()) {
            ctx.breaks.extend(pending);
        }
        Vec::new()
    }

    fn if_expr(&mut self, e: &ast::IfExpr, preds: Vec<Pending>) -> Vec<Pending> {
        let cond = e.condition();
        let full = format!("if {}", cond.as_ref().map_or_else(String::new, label::expr));
        let start = e.syntax().text_range().start();
        let end = cond
            .as_ref()
            .map_or(start, |c| c.syntax().text_range().end());
        let id = self.node(NodeKind::Branch, "if", &full, (start, end), preds);
        if let Some(c) = &cond {
            let fx = effects::scan([c.syntax()]);
            self.apply_effects(&id, &fx);
        }
        let (yes, no) = match cond.as_ref().and_then(first_let_pattern) {
            Some(pat) => (truncate(&pat).0, "else".to_owned()),
            None => ("yes".to_owned(), "no".to_owned()),
        };

        self.depth += 1;
        let mut out = match e.then_branch() {
            Some(b) => self.scoped(&id, "then", |s| {
                s.block(&b, vec![Pending::flow(&id, Some(&yes))])
            }),
            None => vec![Pending::flow(&id, Some(&yes))],
        };
        self.depth -= 1;
        let no_edge = vec![Pending::flow(&id, Some(&no))];
        out.extend(match e.else_branch() {
            Some(ast::ElseBranch::Block(b)) => {
                self.depth += 1;
                let rest = self.scoped(&id, "else", |s| s.block(&b, no_edge));
                self.depth -= 1;
                rest
            }
            // `else if` stays at the same depth: it reads as one multi-way branch.
            Some(ast::ElseBranch::IfExpr(elif)) => self.if_expr(&elif, no_edge),
            None => no_edge,
        });
        out
    }

    fn match_expr(&mut self, e: &ast::MatchExpr, preds: Vec<Pending>) -> Vec<Pending> {
        let scrutinee = e.expr();
        let full = format!(
            "match {}",
            scrutinee.as_ref().map_or_else(String::new, label::expr)
        );
        let start = e.syntax().text_range().start();
        let end = scrutinee
            .as_ref()
            .map_or(start, |s| s.syntax().text_range().end());
        let id = self.node(NodeKind::Branch, "match", &full, (start, end), preds);
        if let Some(s) = &scrutinee {
            let fx = effects::scan([s.syntax()]);
            self.apply_effects(&id, &fx);
        }

        let arms: Vec<ast::MatchArm> = e
            .match_arm_list()
            .into_iter()
            .flat_map(|l| l.arms())
            .collect();
        let mut shown: Vec<(String, ast::MatchArm)> =
            arms.iter().map(|a| (arm_label(a), a.clone())).collect();
        let mut hidden: Vec<ast::MatchArm> = Vec::new();

        if let Some(max) = self.rules.max_arms
            && shown.len() > max
        {
            // C3a: arms with the same simple body share one edge: `A | B | C`.
            let mut merged: Vec<(String, ast::MatchArm)> = Vec::new();
            for (label, arm) in shown {
                let key = arm
                    .expr()
                    .filter(|b| !is_control_flow(b))
                    .map(|b| normalize(&b.syntax().to_string()));
                let same = key.as_ref().and_then(|k| {
                    merged.iter_mut().find(|(_, other)| {
                        other
                            .expr()
                            .filter(|b| !is_control_flow(b))
                            .map(|b| normalize(&b.syntax().to_string()))
                            .as_ref()
                            == Some(k)
                    })
                });
                match same {
                    Some((existing, _)) => {
                        existing.push_str(" | ");
                        existing.push_str(&label);
                    }
                    None => merged.push((label, arm)),
                }
            }
            shown = merged;
            // C3b: past the limit, keep the first `max - 2` arms and fold the rest.
            if shown.len() > max {
                let keep = max.saturating_sub(2).max(1);
                hidden = shown.split_off(keep).into_iter().map(|(_, a)| a).collect();
            }
        }

        self.depth += 1;
        let mut out = Vec::new();
        for (i, (label, arm)) in shown.iter().enumerate() {
            let edge_label = truncate(label).0;
            let preds = vec![Pending::flow(&id, Some(&edge_label))];
            let rest = self.scoped(&id, &format!("arm{i}"), |s| match arm.expr() {
                Some(body) if is_empty(&body) => preds,
                Some(body) => s.expr(&body, preds),
                None => preds,
            });
            out.extend(rest);
        }
        if !hidden.is_empty() {
            let patterns: Vec<String> = hidden.iter().map(arm_label).collect();
            let start = hidden[0].syntax().text_range().start();
            let end = hidden[hidden.len() - 1].syntax().text_range().end();
            let more = self.node(
                NodeKind::Stmt,
                "more",
                &format!("+{} more arms", hidden.len()),
                (start, end),
                vec![Pending::flow(&id, Some("…"))],
            );
            if let Some(node) = self.graph.nodes.last_mut() {
                node.detail = Some(patterns.join("\n"));
            }
            let fx = effects::scan(
                hidden
                    .iter()
                    .filter_map(|a| a.expr())
                    .map(|e| e.syntax().clone())
                    .collect::<Vec<_>>()
                    .iter(),
            );
            self.apply_effects(&more, &fx);
            if hidden
                .iter()
                .any(|a| a.expr().is_none_or(|b| !diverges(&b)))
            {
                out.push(Pending::flow(&more, None));
            }
        }
        self.depth -= 1;
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn looping(
        &mut self,
        syntax: &SyntaxNode,
        keyword: Option<ra_ap_syntax::SyntaxToken>,
        condition: Option<SyntaxNode>,
        header: String,
        exit_label: Option<&str>,
        body: Option<ast::BlockExpr>,
        label: Option<ast::Label>,
        preds: Vec<Pending>,
    ) -> Vec<Pending> {
        let start = keyword.map_or(syntax.text_range().start(), |k| k.text_range().start());
        let end = condition
            .as_ref()
            .map_or(start + TextSize::from(4), |c| c.text_range().end());
        let full = match label.as_ref().and_then(|l| l.lifetime()) {
            Some(l) => format!("{}: {header}", l.text()),
            None => header,
        };
        let head = self.node(NodeKind::Loop, "loop", &full, (start, end), preds);
        if let Some(c) = &condition {
            let fx = effects::scan([c]);
            self.apply_effects(&head, &fx);
        }

        self.loops.push(LoopCtx {
            label: label
                .and_then(|l| l.lifetime())
                .map(|l| l.text().to_owned()),
            head: Some(head.clone()),
            breaks: Vec::new(),
        });
        self.push_group(&head, NodeKind::Loop, &full);
        self.depth += 1;
        let into_body = vec![Pending::flow(&head, None)];
        let back = match &body {
            Some(b) => self.scoped(&head, "body", |s| s.block(b, into_body)),
            None => into_body,
        };
        self.depth -= 1;
        self.pop_group();
        for p in back {
            self.edge(&p.from, &head, EdgeKind::LoopBack, p.label);
        }
        let ctx = self.loops.pop().expect("pushed above");
        let mut out = ctx.breaks;
        if let Some(l) = exit_label {
            out.push(Pending::flow(&head, Some(l)));
        }
        out
    }
}

/// Constructs drawn as structure (and collapsed whole by C5).
fn is_control_flow(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::IfExpr(_)
        | ast::Expr::MatchExpr(_)
        | ast::Expr::LoopExpr(_)
        | ast::Expr::WhileExpr(_)
        | ast::Expr::ForExpr(_) => true,
        ast::Expr::BlockExpr(b) => {
            b.async_token().is_none()
                && b.const_token().is_none()
                && b.gen_token().is_none()
                && b.try_block_modifier().is_none()
                && b.stmt_list().is_some_and(|l| {
                    l.statements().next().is_some()
                        || l.tail_expr().is_some_and(|t| is_control_flow(&t))
                })
        }
        _ => false,
    }
}

/// C7: no arm or branch does anything to control flow (no `?`, `return`, `break`,
/// `continue`, panic or `.await`, no loops): it only computes a value.
fn picks_value(e: &ast::Expr) -> bool {
    let fx = effects::scan([e.syntax()]);
    let loops = e.syntax().descendants().any(|n| {
        ast::LoopExpr::can_cast(n.kind())
            || ast::WhileExpr::can_cast(n.kind())
            || ast::ForExpr::can_cast(n.kind())
    });
    !(fx.tries
        || fx.returns
        || fx.panics
        || fx.awaits
        || loops
        || !fx.breaks.is_empty()
        || !fx.continues.is_empty())
}

/// Header text for a construct collapsed by C5 or folded by C7.
fn header(e: &ast::Expr) -> String {
    match e {
        ast::Expr::IfExpr(i) => format!(
            "if {}",
            i.condition().map_or_else(String::new, |c| label::expr(&c))
        ),
        ast::Expr::MatchExpr(m) => format!(
            "match {}",
            m.expr().map_or_else(String::new, |s| label::expr(&s))
        ),
        ast::Expr::LoopExpr(_) => "loop".into(),
        ast::Expr::WhileExpr(w) => format!(
            "while {}",
            w.condition().map_or_else(String::new, |c| label::expr(&c))
        ),
        ast::Expr::ForExpr(f) => format!(
            "for {} in {}",
            f.pat()
                .map_or_else(String::new, |p| label::source(p.syntax())),
            f.iterable().map_or_else(String::new, |i| label::expr(&i))
        ),
        _ => "{ … }".into(),
    }
}

fn has_let(e: &ast::Expr) -> bool {
    first_let_pattern(e).is_some()
}

/// The pattern of the first `let` in an `if let`/`while let`/let-chain condition.
fn first_let_pattern(e: &ast::Expr) -> Option<String> {
    let found = std::iter::once(e.syntax().clone())
        .chain(e.syntax().descendants())
        .find_map(ast::LetExpr::cast)?;
    Some(label::source(found.pat()?.syntax()))
}

fn arm_label(arm: &ast::MatchArm) -> String {
    let pat = arm
        .pat()
        .map_or_else(|| "_".to_owned(), |p| label::source(p.syntax()));
    match arm.guard().and_then(|g| g.condition()) {
        Some(cond) => format!("{pat} if {}", label::expr(&cond)),
        None => pat,
    }
}

fn is_panic_macro(m: &ast::MacroExpr) -> bool {
    m.macro_call()
        .and_then(|c| effects::macro_name(&c))
        .is_some_and(|n| PANIC_MACROS.contains(&n.as_str()))
}

/// `()` or `{}`: an arm that does nothing.
fn is_empty(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::TupleExpr(t) => t.fields().next().is_none(),
        ast::Expr::BlockExpr(b) => {
            b.modifier().is_none()
                && b.stmt_list()
                    .is_some_and(|l| l.statements().next().is_none() && l.tail_expr().is_none())
        }
        _ => false,
    }
}

/// Arm bodies that never fall through (used for the C3 "+N more arms" node).
fn diverges(e: &ast::Expr) -> bool {
    match e {
        ast::Expr::ReturnExpr(_) | ast::Expr::BreakExpr(_) | ast::Expr::ContinueExpr(_) => true,
        ast::Expr::MacroExpr(m) => is_panic_macro(m),
        ast::Expr::BlockExpr(b) => b
            .stmt_list()
            .and_then(|l| l.tail_expr())
            .is_some_and(|t| diverges(&t)),
        _ => false,
    }
}
