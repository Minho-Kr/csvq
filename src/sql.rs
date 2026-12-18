//! A small SQL dialect over one CSV table:
//! `SELECT [DISTINCT] items [FROM t] [WHERE ..] [GROUP BY ..] [HAVING ..]
//!  [ORDER BY .. [ASC|DESC]] [LIMIT n [OFFSET m]]`.

use crate::load::Table;
use crate::value::{compare, like, sort_cmp, Value};
use anyhow::{anyhow, bail, Result};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Quoted(String),
    Num(f64),
    Str(String),
    Sym(&'static str),
}

fn lex(src: &str) -> Result<Vec<(Tok, usize)>> {
    let cs: Vec<(usize, char)> = src.char_indices().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let (pos, c) = cs[i];
        if c.is_whitespace() || c == ';' {
            i += 1;
            continue;
        }
        if c == '\'' || c == '"' || c == '`' || c == '[' {
            let close = if c == '[' { ']' } else { c };
            let mut s = String::new();
            i += 1;
            loop {
                if i >= cs.len() {
                    bail!("unterminated {c} starting at position {pos}");
                }
                let ch = cs[i].1;
                if ch == close {
                    if close != ']' && i + 1 < cs.len() && cs[i + 1].1 == close {
                        s.push(close);
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                s.push(ch);
                i += 1;
            }
            out.push((if c == '\'' { Tok::Str(s) } else { Tok::Quoted(s) }, pos));
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && cs.get(i + 1).is_some_and(|x| x.1.is_ascii_digit())) {
            let mut s = String::new();
            while i < cs.len() && (cs[i].1.is_ascii_digit() || cs[i].1 == '.' || cs[i].1 == 'e' || cs[i].1 == 'E'
                || ((cs[i].1 == '-' || cs[i].1 == '+') && matches!(s.chars().last(), Some('e' | 'E'))))
            {
                s.push(cs[i].1);
                i += 1;
            }
            out.push((Tok::Num(s.parse().map_err(|_| anyhow!("bad number '{s}' at position {pos}"))?), pos));
            continue;
        }
        if c.is_alphanumeric() || c == '_' {
            let mut s = String::new();
            while i < cs.len() && (cs[i].1.is_alphanumeric() || cs[i].1 == '_') {
                s.push(cs[i].1);
                i += 1;
            }
            out.push((Tok::Ident(s), pos));
            continue;
        }
        let two: String = cs[i..cs.len().min(i + 2)].iter().map(|x| x.1).collect();
        let sym = match two.as_str() {
            "!=" | "<>" => Some("!="),
            "<=" => Some("<="),
            ">=" => Some(">="),
            _ => None,
        };
        if let Some(s) = sym {
            out.push((Tok::Sym(s), pos));
            i += 2;
            continue;
        }
        let s = match c {
            ',' => ",",
            '(' => "(",
            ')' => ")",
            '*' => "*",
            '=' => "=",
            '<' => "<",
            '>' => ">",
            '+' => "+",
            '-' => "-",
            '/' => "/",
            '%' => "%",
            _ => bail!("unexpected character '{c}' at position {pos}"),
        };
        out.push((Tok::Sym(s), pos));
        i += 1;
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Agg {
    Count,
    Sum,
    Avg,
    Min,
    Max,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Col(String),
    Idx(usize, String),
    Lit(Value),
    Star,
    Bin(Box<Expr>, &'static str, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Like(Box<Expr>, Box<Expr>, bool),
    IsNull(Box<Expr>, bool),
    In(Box<Expr>, Vec<Expr>, bool),
    Agg(Agg, Box<Expr>, bool),
    Func(String, Vec<Expr>),
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Col(n) | Expr::Idx(_, n) => write!(f, "{n}"),
            Expr::Lit(Value::Str(s)) => write!(f, "'{s}'"),
            Expr::Lit(Value::Null) => write!(f, "NULL"),
            Expr::Lit(v) => write!(f, "{v}"),
            Expr::Star => write!(f, "*"),
            Expr::Bin(a, op, b) => write!(f, "{a} {} {b}", op.to_uppercase()),
            Expr::Not(e) => write!(f, "NOT {e}"),
            Expr::Neg(e) => write!(f, "-{e}"),
            Expr::Like(a, b, n) => write!(f, "{a} {}LIKE {b}", if *n { "NOT " } else { "" }),
            Expr::IsNull(a, n) => write!(f, "{a} IS {}NULL", if *n { "NOT " } else { "" }),
            Expr::In(a, l, n) => {
                let items: Vec<String> = l.iter().map(|e| e.to_string()).collect();
                write!(f, "{a} {}IN ({})", if *n { "NOT " } else { "" }, items.join(", "))
            }
            Expr::Agg(a, e, d) => write!(f, "{}({}{e})", format!("{a:?}").to_uppercase(), if *d { "DISTINCT " } else { "" }),
            Expr::Func(n, args) => {
                let items: Vec<String> = args.iter().map(|e| e.to_string()).collect();
                write!(f, "{}({})", n.to_uppercase(), items.join(", "))
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct SelectItem {
    pub expr: Expr,
    pub alias: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Query {
    pub distinct: bool,
    pub items: Vec<SelectItem>,
    pub filter: Option<Expr>,
    pub group_by: Vec<Expr>,
    pub having: Option<Expr>,
    pub order_by: Vec<(Expr, bool)>,
    pub limit: Option<usize>,
    pub offset: usize,
}

const KEYWORDS: [&str; 20] = [
    "SELECT", "FROM", "WHERE", "GROUP", "BY", "HAVING", "ORDER", "LIMIT", "OFFSET", "AND", "OR", "NOT", "LIKE", "IS", "NULL",
    "AS", "ASC", "DESC", "IN", "DISTINCT",
];

struct Parser {
    toks: Vec<(Tok, usize)>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i).map(|t| &t.0)
    }
    fn here(&self) -> String {
        match self.toks.get(self.i) {
            Some((t, p)) => format!("at position {p} near {t:?}"),
            None => "at end of query".into(),
        }
    }
    fn kw(&self, k: &str) -> bool {
        matches!(self.peek(), Some(Tok::Ident(s)) if s.eq_ignore_ascii_case(k))
    }
    fn eat_kw(&mut self, k: &str) -> bool {
        let ok = self.kw(k);
        if ok {
            self.i += 1;
        }
        ok
    }
    fn expect_kw(&mut self, k: &str) -> Result<()> {
        if !self.eat_kw(k) {
            bail!("expected {k} {}", self.here());
        }
        Ok(())
    }
    fn sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(x)) if *x == s)
    }
    fn eat_sym(&mut self, s: &str) -> bool {
        let ok = self.sym(s);
        if ok {
            self.i += 1;
        }
        ok
    }
    fn expect_sym(&mut self, s: &str) -> Result<()> {
        if !self.eat_sym(s) {
            bail!("expected '{s}' {}", self.here());
        }
        Ok(())
    }
    fn name(&mut self) -> Result<String> {
        match self.peek().cloned() {
            Some(Tok::Ident(s)) if !KEYWORDS.iter().any(|k| s.eq_ignore_ascii_case(k)) => {
                self.i += 1;
                Ok(s)
            }
            Some(Tok::Quoted(s)) => {
                self.i += 1;
                Ok(s)
            }
            _ => bail!("expected a name {}", self.here()),
        }
    }

    fn query(&mut self) -> Result<Query> {
        self.expect_kw("SELECT")?;
        let distinct = self.eat_kw("DISTINCT");
        let mut items = Vec::new();
        loop {
            let expr = if self.eat_sym("*") { Expr::Star } else { self.expr()? };
            let explicit = self.eat_kw("AS");
            let alias = if explicit
                || matches!(self.peek(), Some(Tok::Quoted(_)))
                || matches!(self.peek(), Some(Tok::Ident(s)) if !KEYWORDS.iter().any(|k| s.eq_ignore_ascii_case(k)))
            {
                Some(self.name()?)
            } else {
                None
            };
            items.push(SelectItem { expr, alias });
            if !self.eat_sym(",") {
                break;
            }
        }
        if self.eat_kw("FROM") {
            match self.peek() {
                Some(Tok::Ident(_) | Tok::Quoted(_) | Tok::Str(_)) => self.i += 1,
                _ => bail!("expected a table name {}", self.here()),
            }
        }
        let filter = if self.eat_kw("WHERE") { Some(self.expr()?) } else { None };
        let mut group_by = Vec::new();
        if self.eat_kw("GROUP") {
            self.expect_kw("BY")?;
            loop {
                group_by.push(self.expr()?);
                if !self.eat_sym(",") {
                    break;
                }
            }
        }
        let having = if self.eat_kw("HAVING") { Some(self.expr()?) } else { None };
        let mut order_by = Vec::new();
        if self.eat_kw("ORDER") {
            self.expect_kw("BY")?;
            loop {
                let e = self.expr()?;
                let desc = if self.eat_kw("DESC") {
                    true
                } else {
                    self.eat_kw("ASC");
                    false
                };
                order_by.push((e, desc));
                if !self.eat_sym(",") {
                    break;
                }
            }
        }
        let mut limit = None;
        let mut offset = 0;
        if self.eat_kw("LIMIT") {
            limit = Some(self.count()?);
            if self.eat_kw("OFFSET") {
                offset = self.count()?;
            }
        }
        if self.i < self.toks.len() {
            bail!("unexpected input {}", self.here());
        }
        Ok(Query { distinct, items, filter, group_by, having, order_by, limit, offset })
    }

    fn count(&mut self) -> Result<usize> {
        match self.peek() {
            Some(Tok::Num(n)) if *n >= 0.0 && n.fract() == 0.0 => {
                let n = *n as usize;
                self.i += 1;
                Ok(n)
            }
            _ => bail!("expected a whole number {}", self.here()),
        }
    }

    fn expr(&mut self) -> Result<Expr> {
        let mut e = self.and()?;
        while self.eat_kw("OR") {
            e = Expr::Bin(Box::new(e), "or", Box::new(self.and()?));
        }
        Ok(e)
    }
    fn and(&mut self) -> Result<Expr> {
        let mut e = self.not()?;
        while self.eat_kw("AND") {
            e = Expr::Bin(Box::new(e), "and", Box::new(self.not()?));
        }
        Ok(e)
    }
    fn not(&mut self) -> Result<Expr> {
        if self.eat_kw("NOT") {
            return Ok(Expr::Not(Box::new(self.not()?)));
        }
        self.cmp()
    }
    fn cmp(&mut self) -> Result<Expr> {
        let left = self.add()?;
        for op in ["=", "!=", "<=", ">=", "<", ">"] {
            if self.eat_sym(op) {
                return Ok(Expr::Bin(Box::new(left), op, Box::new(self.add()?)));
            }
        }
        let save = self.i;
        let neg = self.eat_kw("NOT");
        if self.eat_kw("LIKE") {
            return Ok(Expr::Like(Box::new(left), Box::new(self.add()?), neg));
        }
        if self.eat_kw("IN") {
            self.expect_sym("(")?;
            let mut list = vec![self.expr()?];
            while self.eat_sym(",") {
                list.push(self.expr()?);
            }
            self.expect_sym(")")?;
            return Ok(Expr::In(Box::new(left), list, neg));
        }
        self.i = save;
        if self.eat_kw("IS") {
            let neg = self.eat_kw("NOT");
            self.expect_kw("NULL")?;
            return Ok(Expr::IsNull(Box::new(left), neg));
        }
        Ok(left)
    }
    fn add(&mut self) -> Result<Expr> {
        let mut e = self.mul()?;
        loop {
            if self.eat_sym("+") {
                e = Expr::Bin(Box::new(e), "+", Box::new(self.mul()?));
            } else if self.eat_sym("-") {
                e = Expr::Bin(Box::new(e), "-", Box::new(self.mul()?));
            } else {
                return Ok(e);
            }
        }
    }
    fn mul(&mut self) -> Result<Expr> {
        let mut e = self.unary()?;
        loop {
            let op = ["*", "/", "%"].into_iter().find(|o| self.sym(o));
            match op {
                Some(o) => {
                    self.i += 1;
                    e = Expr::Bin(Box::new(e), o, Box::new(self.unary()?));
                }
                None => return Ok(e),
            }
        }
    }
    fn unary(&mut self) -> Result<Expr> {
        if self.eat_sym("-") {
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        self.primary()
    }
    fn primary(&mut self) -> Result<Expr> {
        let tok = self.peek().cloned().ok_or_else(|| anyhow!("unexpected end of query"))?;
        match tok {
            Tok::Num(n) => {
                self.i += 1;
                Ok(Expr::Lit(Value::Num(n)))
            }
            Tok::Str(s) => {
                self.i += 1;
                Ok(Expr::Lit(Value::Str(s)))
            }
            Tok::Quoted(s) => {
                self.i += 1;
                Ok(Expr::Col(s))
            }
            Tok::Sym("(") => {
                self.i += 1;
                let e = self.expr()?;
                self.expect_sym(")")?;
                Ok(e)
            }
            Tok::Ident(s) if s.eq_ignore_ascii_case("NULL") => {
                self.i += 1;
                Ok(Expr::Lit(Value::Null))
            }
            Tok::Ident(s) if matches!(self.toks.get(self.i + 1), Some((Tok::Sym("("), _))) => {
                self.i += 2;
                let up = s.to_ascii_uppercase();
                let agg = match up.as_str() {
                    "COUNT" => Some(Agg::Count),
                    "SUM" => Some(Agg::Sum),
                    "AVG" | "MEAN" => Some(Agg::Avg),
                    "MIN" => Some(Agg::Min),
                    "MAX" => Some(Agg::Max),
                    _ => None,
                };
                if let Some(a) = agg {
                    let distinct = self.eat_kw("DISTINCT");
                    let arg = if self.eat_sym("*") {
                        if a != Agg::Count {
                            bail!("only COUNT accepts *");
                        }
                        Expr::Star
                    } else {
                        self.expr()?
                    };
                    self.expect_sym(")")?;
                    return Ok(Expr::Agg(a, Box::new(arg), distinct));
                }
                if !["LOWER", "UPPER", "LENGTH", "ABS", "ROUND", "COALESCE", "TRIM"].contains(&up.as_str()) {
                    bail!("unknown function {up}");
                }
                let mut args = Vec::new();
                if !self.eat_sym(")") {
                    loop {
                        args.push(self.expr()?);
                        if !self.eat_sym(",") {
                            break;
                        }
                    }
                    self.expect_sym(")")?;
                }
                Ok(Expr::Func(up, args))
            }
            Tok::Ident(_) => Ok(Expr::Col(self.name()?)),
            _ => bail!("unexpected token {}", self.here()),
        }
    }
}

pub fn parse(sql: &str) -> Result<Query> {
    let toks = lex(sql)?;
    Parser { toks, i: 0 }.query()
}

fn resolve(e: &mut Expr, t: &Table) -> Result<()> {
    match e {
        Expr::Col(name) => {
            let i = t.headers.iter().position(|h| h == name).or_else(|| t.headers.iter().position(|h| h.eq_ignore_ascii_case(name))).ok_or_else(|| {
                anyhow!("unknown column '{name}' (columns: {})", t.headers.join(", "))
            })?;
            *e = Expr::Idx(i, t.headers[i].clone());
        }
        Expr::Bin(a, _, b) | Expr::Like(a, b, _) => {
            resolve(a, t)?;
            resolve(b, t)?;
        }
        Expr::Not(a) | Expr::Neg(a) | Expr::IsNull(a, _) | Expr::Agg(_, a, _) => resolve(a, t)?,
        Expr::In(a, l, _) => {
            resolve(a, t)?;
            for x in l {
                resolve(x, t)?;
            }
        }
        Expr::Func(_, args) => {
            for x in args {
                resolve(x, t)?;
            }
        }
        Expr::Idx(..) | Expr::Lit(_) | Expr::Star => {}
    }
    Ok(())
}

fn has_agg(e: &Expr) -> bool {
    match e {
        Expr::Agg(..) => true,
        Expr::Bin(a, _, b) | Expr::Like(a, b, _) => has_agg(a) || has_agg(b),
        Expr::Not(a) | Expr::Neg(a) | Expr::IsNull(a, _) => has_agg(a),
        Expr::In(a, l, _) => has_agg(a) || l.iter().any(has_agg),
        Expr::Func(_, args) => args.iter().any(has_agg),
        _ => false,
    }
}

fn bool_val(b: Option<bool>) -> Value {
    match b {
        Some(true) => Value::Num(1.0),
        Some(false) => Value::Num(0.0),
        None => Value::Null,
    }
}

fn arith(a: Value, op: &str, b: Value) -> Value {
    match (a.as_num(), b.as_num()) {
        (Some(x), Some(y)) => match op {
            "+" => Value::Num(x + y),
            "-" => Value::Num(x - y),
            "*" => Value::Num(x * y),
            "/" if y != 0.0 => Value::Num(x / y),
            "%" if y != 0.0 => Value::Num(x % y),
            _ => Value::Null,
        },
        _ => Value::Null,
    }
}

/// Rows a value is evaluated against: one row, or a group of rows.
enum Ctx<'a> {
    Row(&'a [Value]),
    Group(&'a [&'a Vec<Value>]),
}

fn eval(e: &Expr, ctx: &Ctx) -> Result<Value> {
    Ok(match e {
        Expr::Idx(i, _) => match ctx {
            Ctx::Row(r) => r[*i].clone(),
            Ctx::Group(g) => g.first().map(|r| r[*i].clone()).unwrap_or(Value::Null),
        },
        Expr::Col(n) => bail!("unresolved column {n}"),
        Expr::Lit(v) => v.clone(),
        Expr::Star => Value::Null,
        Expr::Neg(a) => match eval(a, ctx)?.as_num() {
            Some(x) => Value::Num(-x),
            None => Value::Null,
        },
        Expr::Not(a) => {
            let v = eval(a, ctx)?;
            if v.is_null() { Value::Null } else { bool_val(Some(!v.truthy())) }
        }
        Expr::Bin(a, op, b) => {
            let (x, y) = (eval(a, ctx)?, eval(b, ctx)?);
            match *op {
                "and" => bool_val(Some(x.truthy() && y.truthy())),
                "or" => bool_val(Some(x.truthy() || y.truthy())),
                "+" | "-" | "*" | "/" | "%" => arith(x, op, y),
                _ => bool_val(compare(&x, &y).map(|o| match *op {
                    "=" => o == Ordering::Equal,
                    "!=" => o != Ordering::Equal,
                    "<" => o == Ordering::Less,
                    ">" => o == Ordering::Greater,
                    "<=" => o != Ordering::Greater,
                    _ => o != Ordering::Less,
                })),
            }
        }
        Expr::Like(a, p, neg) => {
            let (x, y) = (eval(a, ctx)?, eval(p, ctx)?);
            if x.is_null() || y.is_null() {
                Value::Null
            } else {
                bool_val(Some(like(&x.to_string(), &y.to_string()) != *neg))
            }
        }
        Expr::IsNull(a, neg) => bool_val(Some(eval(a, ctx)?.is_null() != *neg)),
        Expr::In(a, list, neg) => {
            let x = eval(a, ctx)?;
            if x.is_null() {
                Value::Null
            } else {
                let mut found = false;
                for item in list {
                    if compare(&x, &eval(item, ctx)?) == Some(Ordering::Equal) {
                        found = true;
                        break;
                    }
                }
                bool_val(Some(found != *neg))
            }
        }
        Expr::Func(name, args) => {
            let vals: Vec<Value> = args.iter().map(|a| eval(a, ctx)).collect::<Result<_>>()?;
            let first = vals.first().cloned().unwrap_or(Value::Null);
            match name.as_str() {
                "COALESCE" => vals.into_iter().find(|v| !v.is_null()).unwrap_or(Value::Null),
                _ if first.is_null() => Value::Null,
                "LOWER" => Value::Str(first.to_string().to_lowercase()),
                "UPPER" => Value::Str(first.to_string().to_uppercase()),
                "TRIM" => Value::Str(first.to_string().trim().to_string()),
                "LENGTH" => Value::Num(first.to_string().chars().count() as f64),
                "ABS" => first.as_num().map(|x| Value::Num(x.abs())).unwrap_or(Value::Null),
                "ROUND" => {
                    let d = vals.get(1).and_then(|v| v.as_num()).unwrap_or(0.0);
                    let p = 10f64.powi(d as i32);
                    first.as_num().map(|x| Value::Num((x * p).round() / p)).unwrap_or(Value::Null)
                }
                _ => bail!("unknown function {name}"),
            }
        }
        Expr::Agg(agg, arg, distinct) => {
            let Ctx::Group(rows) = ctx else { bail!("aggregate {e} used outside an aggregate query") };
            if matches!(**arg, Expr::Star) {
                return Ok(Value::Num(rows.len() as f64));
            }
            let mut vals = Vec::new();
            for r in rows.iter() {
                let v = eval(arg, &Ctx::Row(r))?;
                if !v.is_null() {
                    vals.push(v);
                }
            }
            if *distinct {
                let mut seen = HashSet::new();
                vals.retain(|v| seen.insert(v.to_string()));
            }
            match agg {
                Agg::Count => Value::Num(vals.len() as f64),
                Agg::Sum | Agg::Avg => {
                    let nums: Vec<f64> = vals.iter().filter_map(|v| v.as_num()).collect();
                    if nums.is_empty() {
                        Value::Null
                    } else if *agg == Agg::Sum {
                        Value::Num(nums.iter().sum())
                    } else {
                        Value::Num(nums.iter().sum::<f64>() / nums.len() as f64)
                    }
                }
                Agg::Min => vals.into_iter().min_by(sort_cmp).unwrap_or(Value::Null),
                Agg::Max => vals.into_iter().max_by(sort_cmp).unwrap_or(Value::Null),
            }
        }
    })
}

/// A query result.
#[derive(Debug, Clone)]
pub struct ResultSet {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

enum OrderKey {
    Output(usize),
    Expr(Expr),
}

/// Parse and run a query against a table.
pub fn run(sql: &str, table: &Table) -> Result<ResultSet> {
    let mut q = parse(sql)?;
    // Expand `*`.
    let mut items = Vec::new();
    for it in q.items.drain(..) {
        if it.expr == Expr::Star {
            for (i, h) in table.headers.iter().enumerate() {
                items.push(SelectItem { expr: Expr::Idx(i, h.clone()), alias: None });
            }
        } else {
            items.push(it);
        }
    }
    let headers: Vec<String> = items.iter().map(|it| it.alias.clone().unwrap_or_else(|| it.expr.to_string())).collect();
    // ORDER BY: position, alias / output name, or an expression.
    let mut order = Vec::new();
    for (e, desc) in q.order_by.drain(..) {
        let key = match &e {
            Expr::Lit(Value::Num(n)) => {
                let p = *n as usize;
                if p < 1 || p > items.len() {
                    bail!("ORDER BY position {n} is out of range");
                }
                OrderKey::Output(p - 1)
            }
            Expr::Col(name) if items.iter().any(|it| it.alias.as_deref() == Some(name)) => {
                OrderKey::Output(items.iter().position(|it| it.alias.as_deref() == Some(name)).unwrap())
            }
            Expr::Col(name) if table.col_index(name).is_none() && headers.iter().any(|h| h == name) => {
                OrderKey::Output(headers.iter().position(|h| h == name).unwrap())
            }
            _ => {
                let pos = headers.iter().position(|h| *h == e.to_string());
                match pos {
                    Some(p) => OrderKey::Output(p),
                    None => OrderKey::Expr(e),
                }
            }
        };
        order.push((key, desc));
    }
    for it in items.iter_mut() {
        resolve(&mut it.expr, table)?;
    }
    for (k, _) in order.iter_mut() {
        if let OrderKey::Expr(e) = k {
            resolve(e, table)?;
        }
    }
    for e in q.group_by.iter_mut().chain(q.filter.iter_mut()).chain(q.having.iter_mut()) {
        resolve(e, table)?;
    }
    if q.filter.as_ref().is_some_and(has_agg) {
        bail!("aggregates are not allowed in WHERE (use HAVING)");
    }
    let typed: Vec<Vec<Value>> = table.rows.iter().map(|r| r.iter().map(|c| Value::from_cell(c)).collect()).collect();
    let mut kept: Vec<&Vec<Value>> = Vec::new();
    for r in &typed {
        let ok = match &q.filter {
            Some(f) => eval(f, &Ctx::Row(r))?.truthy(),
            None => true,
        };
        if ok {
            kept.push(r);
        }
    }
    let aggregate = !q.group_by.is_empty() || q.having.is_some() || items.iter().any(|it| has_agg(&it.expr))
        || order.iter().any(|(k, _)| matches!(k, OrderKey::Expr(e) if has_agg(e)));
    // Each output row with its extra sort keys.
    let mut out: Vec<(Vec<Value>, Vec<Value>)> = Vec::new();
    let mut emit = |ctx: Ctx| -> Result<()> {
        let row = items.iter().map(|it| eval(&it.expr, &ctx)).collect::<Result<Vec<_>>>()?;
        let mut keys = Vec::new();
        for (k, _) in &order {
            keys.push(match k {
                OrderKey::Output(p) => row[*p].clone(),
                OrderKey::Expr(e) => eval(e, &ctx)?,
            });
        }
        out.push((row, keys));
        Ok(())
    };
    if aggregate {
        let mut groups: Vec<Vec<&Vec<Value>>> = Vec::new();
        if q.group_by.is_empty() {
            groups.push(kept);
        } else {
            let mut index: HashMap<String, usize> = HashMap::new();
            for r in kept {
                let mut key = String::new();
                for g in &q.group_by {
                    let v = eval(g, &Ctx::Row(r))?;
                    key.push_str(&format!("{}\u{1f}{}\u{1e}", matches!(v, Value::Null) as u8, v));
                }
                let n = groups.len();
                let gi = *index.entry(key).or_insert(n);
                if gi == n {
                    groups.push(Vec::new());
                }
                groups[gi].push(r);
            }
        }
        for g in &groups {
            if let Some(h) = &q.having {
                if !eval(h, &Ctx::Group(g))?.truthy() {
                    continue;
                }
            }
            emit(Ctx::Group(g))?;
        }
    } else {
        for r in kept {
            emit(Ctx::Row(r))?;
        }
    }
    if q.distinct {
        let mut seen = HashSet::new();
        out.retain(|(r, _)| seen.insert(r.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>().join("\u{1f}")));
    }
    if !order.is_empty() {
        out.sort_by(|a, b| {
            for (i, (_, desc)) in order.iter().enumerate() {
                let o = sort_cmp(&a.1[i], &b.1[i]);
                let o = if *desc { o.reverse() } else { o };
                if o != Ordering::Equal {
                    return o;
                }
            }
            Ordering::Equal
        });
    }
    let rows = out.into_iter().skip(q.offset).take(q.limit.unwrap_or(usize::MAX)).map(|(r, _)| r).collect();
    Ok(ResultSet { headers, rows })
}

