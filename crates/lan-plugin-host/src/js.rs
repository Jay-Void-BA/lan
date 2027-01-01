//! A compact, deterministic pure-Rust interpreter for the constrained BPX v2 handler subset.
//!
//! It is **not** a general JavaScript engine. It parses the embedded `manifest` object and the
//! `handlers` object of a `.bpx.js` descriptor and executes handler bodies written in a small,
//! documented subset (variable declarations, `return`, `if`, `while`, string / number / boolean
//! literals, member access, function calls into the frozen bridge, `+` concatenation and basic
//! comparisons). This makes BPX v2 packages run deterministically and identically on Linux,
//! Android and iOS with zero JIT. A real QuickJS backend can replace this interpreter behind the
//! `quickjs` feature without touching the dispatcher or the bridge.

use std::collections::BTreeMap;
use std::time::Instant;

use crate::bridge::HostBridge;
use crate::error::PluginError;
use crate::policy::SandboxBudget;
use crate::value::Value;

// ---- tokens ---------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Ident(String),
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
    Op(String),
    Punct(char),
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || ch == '$'
}

fn is_ident_part(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'
}

fn tokenize(source: &str) -> Result<Vec<Token>, PluginError> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            continue;
        }
        if ch == '"' || ch == '\'' || ch == '`' {
            let quote = ch;
            i += 1;
            let mut buf = String::new();
            while i < chars.len() && chars[i] != quote {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    let mapped = match chars[i + 1] {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '0' => '\0',
                        other => other,
                    };
                    buf.push(mapped);
                    i += 2;
                } else {
                    buf.push(chars[i]);
                    i += 1;
                }
            }
            if i >= chars.len() {
                return Err(PluginError::ScriptError("unterminated string".to_string()));
            }
            i += 1;
            tokens.push(Token::Str(buf));
            continue;
        }
        if ch.is_ascii_digit() || (ch == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit()) {
            let start = i;
            let mut seen_dot = false;
            while i < chars.len()
                && (chars[i].is_ascii_digit() || (chars[i] == '.' && !seen_dot))
            {
                if chars[i] == '.' {
                    seen_dot = true;
                }
                i += 1;
            }
            let literal: String = chars[start..i].iter().collect();
            let number = literal.parse::<f64>().map_err(|_| {
                PluginError::ScriptError(format!("invalid number literal: {literal}"))
            })?;
            tokens.push(Token::Num(number));
            continue;
        }
        if is_ident_start(ch) {
            let start = i;
            i += 1;
            while i < chars.len() && is_ident_part(chars[i]) {
                i += 1;
            }
            let ident: String = chars[start..i].iter().collect();
            match ident.as_str() {
                "true" => tokens.push(Token::Bool(true)),
                "false" => tokens.push(Token::Bool(false)),
                "null" | "undefined" => tokens.push(Token::Null),
                _ => tokens.push(Token::Ident(ident)),
            }
            continue;
        }

        let three: String = chars[i..(i + 3).min(chars.len())].iter().collect();
        if three == "===" || three == "!==" {
            tokens.push(Token::Op(three));
            i += 3;
            continue;
        }
        let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
        if matches!(
            two.as_str(),
            "==" | "!=" | "<=" | ">=" | "&&" | "||" | "=>"
        ) {
            tokens.push(Token::Op(two));
            i += 2;
            continue;
        }
        if "+-*/<>=!".contains(ch) {
            tokens.push(Token::Op(ch.to_string()));
            i += 1;
            continue;
        }
        if "(){}[],;.:".contains(ch) {
            tokens.push(Token::Punct(ch));
            i += 1;
            continue;
        }
        return Err(PluginError::ScriptError(format!(
            "unexpected character {ch:?}"
        )));
    }
    Ok(tokens)
}

// ---- AST ------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Stmt {
    Let(String, Expr),
    Return(Expr),
    While(Expr, Vec<Stmt>),
    If(Expr, Vec<Stmt>, Option<Vec<Stmt>>),
    Expr(Expr),
    Block(Vec<Stmt>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Expr {
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
    Ident(String),
    Member(Box<Expr>, String),
    Call(Box<Expr>, Vec<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Unary(String, Box<Expr>),
    Assign(Box<Expr>, Box<Expr>),
    Array(Vec<Expr>),
    Object(Vec<(String, Expr)>),
}

/// A parsed handler function.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Function {
    pub(crate) params: Vec<String>,
    pub(crate) body: Vec<Stmt>,
}

// ---- parser ---------------------------------------------------------------

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).cloned();
        if token.is_some() {
            self.pos += 1;
        }
        token
    }

    fn peek_punct(&self, target: char) -> bool {
        matches!(self.peek(), Some(Token::Punct(c)) if *c == target)
    }

    fn eat_punct(&mut self, target: char) -> bool {
        if self.peek_punct(target) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_punct(&mut self, target: char) -> Result<(), PluginError> {
        if self.eat_punct(target) {
            Ok(())
        } else {
            Err(PluginError::ScriptError(format!(
                "expected '{target}' in script"
            )))
        }
    }

    fn eat_op(&mut self, target: &str) -> bool {
        if matches!(self.peek(), Some(Token::Op(op)) if op.as_str() == target) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_handler_entries(&mut self) -> Result<BTreeMap<String, Function>, PluginError> {
        let mut map = BTreeMap::new();
        loop {
            match self.peek().cloned() {
                None => break,
                Some(Token::Punct(',')) => {
                    self.pos += 1;
                }
                Some(Token::Punct('}')) => break,
                Some(Token::Punct(';')) => {
                    self.pos += 1;
                }
                Some(Token::Ident(name)) | Some(Token::Str(name)) => {
                    self.pos += 1;
                    let function = if self.peek_punct('(') {
                        let params = self.parse_params()?;
                        let body = self.parse_block()?;
                        Function { params, body }
                    } else if self.eat_punct(':') {
                        self.parse_function_value()?
                    } else {
                        return Err(PluginError::ScriptError(format!(
                            "expected '(' or ':' after handler '{name}'"
                        )));
                    };
                    map.insert(name, function);
                }
                Some(other) => {
                    return Err(PluginError::ScriptError(format!(
                        "unexpected token in handlers object: {other:?}"
                    )));
                }
            }
        }
        Ok(map)
    }

    fn parse_function_value(&mut self) -> Result<Function, PluginError> {
        if matches!(self.peek(), Some(Token::Ident(keyword)) if keyword.as_str() == "function") {
            self.pos += 1;
        }
        if self.peek_punct('(') {
            let params = self.parse_params()?;
            if self.eat_op("=>") {
                let body = self.parse_arrow_body()?;
                return Ok(Function { params, body });
            }
            let body = self.parse_block()?;
            return Ok(Function { params, body });
        }
        if let Some(Token::Ident(param)) = self.peek().cloned() {
            let arrow = matches!(self.tokens.get(self.pos + 1), Some(Token::Op(op)) if op.as_str() == "=>");
            if arrow {
                self.pos += 2;
                let body = self.parse_arrow_body()?;
                return Ok(Function {
                    params: vec![param],
                    body,
                });
            }
        }
        Err(PluginError::ScriptError(
            "unsupported handler function form".to_string(),
        ))
    }

    fn parse_arrow_body(&mut self) -> Result<Vec<Stmt>, PluginError> {
        if self.peek_punct('{') {
            self.parse_block()
        } else {
            let expr = self.parse_expression()?;
            Ok(vec![Stmt::Return(expr)])
        }
    }

    fn parse_params(&mut self) -> Result<Vec<String>, PluginError> {
        self.expect_punct('(')?;
        let mut params = Vec::new();
        while !self.peek_punct(')') {
            match self.next() {
                Some(Token::Ident(name)) => params.push(name),
                Some(Token::Punct(',')) => continue,
                _ => {
                    return Err(PluginError::ScriptError(
                        "malformed parameter list".to_string(),
                    ));
                }
            }
        }
        self.expect_punct(')')?;
        Ok(params)
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, PluginError> {
        self.expect_punct('{')?;
        let body = self.parse_statements_until_close()?;
        self.expect_punct('}')?;
        Ok(body)
    }

    fn parse_statements_until_close(&mut self) -> Result<Vec<Stmt>, PluginError> {
        let mut out = Vec::new();
        while let Some(token) = self.peek().cloned() {
            if matches!(token, Token::Punct('}')) {
                break;
            }
            if matches!(token, Token::Punct(';')) {
                self.pos += 1;
                continue;
            }
            out.push(self.parse_statement()?);
        }
        Ok(out)
    }

    fn parse_statement(&mut self) -> Result<Stmt, PluginError> {
        if let Some(Token::Ident(keyword)) = self.peek().cloned() {
            match keyword.as_str() {
                "let" | "const" | "var" => {
                    self.pos += 1;
                    let name = match self.next() {
                        Some(Token::Ident(name)) => name,
                        _ => {
                            return Err(PluginError::ScriptError(
                                "expected identifier after let/const".to_string(),
                            ));
                        }
                    };
                    let value = if self.eat_op("=") {
                        self.parse_expression()?
                    } else {
                        Expr::Null
                    };
                    self.eat_punct(';');
                    return Ok(Stmt::Let(name, value));
                }
                "return" => {
                    self.pos += 1;
                    let value = if self.peek_punct(';') || self.peek_punct('}') {
                        Expr::Null
                    } else {
                        self.parse_expression()?
                    };
                    self.eat_punct(';');
                    return Ok(Stmt::Return(value));
                }
                "while" => {
                    self.pos += 1;
                    self.expect_punct('(')?;
                    let condition = self.parse_expression()?;
                    self.expect_punct(')')?;
                    let body = self.parse_block()?;
                    return Ok(Stmt::While(condition, body));
                }
                "if" => {
                    self.pos += 1;
                    self.expect_punct('(')?;
                    let condition = self.parse_expression()?;
                    self.expect_punct(')')?;
                    let then_branch = self.parse_block()?;
                    let else_branch = if matches!(self.peek(), Some(Token::Ident(k)) if k.as_str() == "else")
                    {
                        self.pos += 1;
                        if self.peek_punct('{') {
                            Some(self.parse_block()?)
                        } else {
                            Some(vec![self.parse_statement()?])
                        }
                    } else {
                        None
                    };
                    return Ok(Stmt::If(condition, then_branch, else_branch));
                }
                _ => {}
            }
        }
        if self.peek_punct('{') {
            let body = self.parse_block()?;
            return Ok(Stmt::Block(body));
        }
        let expr = self.parse_expression()?;
        self.eat_punct(';');
        Ok(Stmt::Expr(expr))
    }

    fn parse_expression(&mut self) -> Result<Expr, PluginError> {
        self.parse_assignment()
    }

    fn parse_assignment(&mut self) -> Result<Expr, PluginError> {
        let left = self.parse_or()?;
        if self.eat_op("=") {
            let right = self.parse_assignment()?;
            return Ok(Expr::Assign(Box::new(left), Box::new(right)));
        }
        Ok(left)
    }

    fn parse_or(&mut self) -> Result<Expr, PluginError> {
        let mut left = self.parse_and()?;
        while self.eat_op("||") {
            let right = self.parse_and()?;
            left = Expr::Binary("||".to_string(), Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, PluginError> {
        let mut left = self.parse_equality()?;
        while self.eat_op("&&") {
            let right = self.parse_equality()?;
            left = Expr::Binary("&&".to_string(), Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, PluginError> {
        let mut left = self.parse_comparison()?;
        loop {
            let op = match self.peek() {
                Some(Token::Op(op))
                    if matches!(op.as_str(), "==" | "===" | "!=" | "!==") =>
                {
                    op.clone()
                }
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_comparison()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, PluginError> {
        let mut left = self.parse_additive()?;
        loop {
            let op = match self.peek() {
                Some(Token::Op(op)) if matches!(op.as_str(), "<" | ">" | "<=" | ">=") => op.clone(),
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_additive()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, PluginError> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = match self.peek() {
                Some(Token::Op(op)) if op.as_str() == "+" || op.as_str() == "-" => op.clone(),
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_multiplicative()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, PluginError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some(Token::Op(op)) if op.as_str() == "*" || op.as_str() == "/" => op.clone(),
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_unary()?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, PluginError> {
        if self.eat_op("!") {
            return Ok(Expr::Unary("!".to_string(), Box::new(self.parse_unary()?)));
        }
        if self.eat_op("-") {
            return Ok(Expr::Unary("-".to_string(), Box::new(self.parse_unary()?)));
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, PluginError> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.eat_punct('.') {
                let property = match self.next() {
                    Some(Token::Ident(name)) => name,
                    Some(Token::Str(name)) => name,
                    _ => {
                        return Err(PluginError::ScriptError(
                            "expected property name after '.'".to_string(),
                        ));
                    }
                };
                expr = Expr::Member(Box::new(expr), property);
            } else if self.peek_punct('(') {
                let args = self.parse_arguments()?;
                expr = Expr::Call(Box::new(expr), args);
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_arguments(&mut self) -> Result<Vec<Expr>, PluginError> {
        self.expect_punct('(')?;
        let mut args = Vec::new();
        while !self.peek_punct(')') {
            args.push(self.parse_expression()?);
            if !self.eat_punct(',') && !self.peek_punct(')') {
                return Err(PluginError::ScriptError(
                    "expected ',' or ')' in argument list".to_string(),
                ));
            }
        }
        self.expect_punct(')')?;
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Expr, PluginError> {
        match self.next() {
            Some(Token::Str(value)) => Ok(Expr::Str(value)),
            Some(Token::Num(value)) => Ok(Expr::Num(value)),
            Some(Token::Bool(value)) => Ok(Expr::Bool(value)),
            Some(Token::Null) => Ok(Expr::Null),
            Some(Token::Ident(name)) => Ok(Expr::Ident(name)),
            Some(Token::Punct('(')) => {
                let expr = self.parse_expression()?;
                self.expect_punct(')')?;
                Ok(expr)
            }
            Some(Token::Punct('[')) => {
                let mut items = Vec::new();
                while !self.peek_punct(']') {
                    items.push(self.parse_expression()?);
                    if !self.eat_punct(',') && !self.peek_punct(']') {
                        return Err(PluginError::ScriptError(
                            "expected ',' or ']' in array literal".to_string(),
                        ));
                    }
                }
                self.expect_punct(']')?;
                Ok(Expr::Array(items))
            }
            Some(Token::Punct('{')) => {
                let mut entries = Vec::new();
                while !self.peek_punct('}') {
                    let key = match self.next() {
                        Some(Token::Ident(key)) => key,
                        Some(Token::Str(key)) => key,
                        _ => {
                            return Err(PluginError::ScriptError(
                                "expected object literal key".to_string(),
                            ));
                        }
                    };
                    if !self.eat_punct(':') {
                        return Err(PluginError::ScriptError(
                            "expected ':' in object literal".to_string(),
                        ));
                    }
                    let value = self.parse_expression()?;
                    entries.push((key, value));
                    if !self.eat_punct(',') && !self.peek_punct('}') {
                        return Err(PluginError::ScriptError(
                            "expected ',' or '}' in object literal".to_string(),
                        ));
                    }
                }
                self.expect_punct('}')?;
                Ok(Expr::Object(entries))
            }
            other => Err(PluginError::ScriptError(format!(
                "unexpected token in expression: {other:?}"
            ))),
        }
    }
}

// ---- public parse entry points --------------------------------------------

/// Extract the embedded `manifest` JSON object from a `.bpx.js` source.
pub(crate) fn extract_manifest_json(source: &str) -> Result<String, PluginError> {
    extract_object_after_key(source, "manifest")
}

/// Parse the `handlers` object of a `.bpx.js` source into named functions.
pub(crate) fn parse_handlers(source: &str) -> Result<BTreeMap<String, Function>, PluginError> {
    let object = match extract_object_after_key(source, "handlers") {
        Ok(object) => object,
        Err(_) => return Ok(BTreeMap::new()),
    };
    if object.len() < 2 {
        return Ok(BTreeMap::new());
    }
    let inner = &object[1..object.len() - 1];
    let tokens = tokenize(inner)?;
    let mut parser = Parser::new(tokens);
    parser.parse_handler_entries()
}

fn extract_object_after_key(source: &str, key: &str) -> Result<String, PluginError> {
    let key_pos = source
        .find(key)
        .ok_or_else(|| PluginError::ScriptError(format!("missing '{key}' in .bpx.js")))?;
    let after = &source[key_pos + key.len()..];
    let colon_rel = after
        .find(':')
        .ok_or_else(|| PluginError::ScriptError(format!("missing ':' after '{key}'")))?;
    let bytes = source.as_bytes();
    let mut idx = key_pos + key.len() + colon_rel + 1;
    while idx < bytes.len() && (bytes[idx] as char).is_ascii_whitespace() {
        idx += 1;
    }
    if idx >= bytes.len() || bytes[idx] != b'{' {
        return Err(PluginError::ScriptError(format!(
            "expected '{{' after '{key}:'"
        )));
    }
    let start = idx;
    let mut depth = 0i32;
    let mut in_string = false;
    let mut quote = b'"';
    let mut escaped = false;
    while idx < bytes.len() {
        let byte = bytes[idx];
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == quote {
                in_string = false;
            }
        } else if byte == b'"' || byte == b'\'' || byte == b'`' {
            in_string = true;
            quote = byte;
        } else if byte == b'{' {
            depth += 1;
        } else if byte == b'}' {
            depth -= 1;
            if depth == 0 {
                return Ok(source[start..=idx].to_string());
            }
        }
        idx += 1;
    }
    Err(PluginError::ScriptError(format!(
        "unbalanced braces after '{key}'"
    )))
}

// ---- interpreter ----------------------------------------------------------

enum Flow {
    Normal,
    Return(Value),
}

struct Interpreter<'b> {
    bridge: &'b mut HostBridge,
    scope: BTreeMap<String, Value>,
    steps: u64,
    max_steps: u64,
    started: Instant,
    max_cpu_ms: u64,
}

impl<'b> Interpreter<'b> {
    fn new(bridge: &'b mut HostBridge, budget: &SandboxBudget, scope: BTreeMap<String, Value>) -> Self {
        let max_cpu_ms = budget.max_cpu_ms.max(1);
        Interpreter {
            bridge,
            scope,
            steps: 0,
            max_steps: max_cpu_ms.saturating_mul(1000).max(10_000),
            started: Instant::now(),
            max_cpu_ms,
        }
    }

    fn tick(&mut self) -> Result<(), PluginError> {
        self.steps += 1;
        if self.steps > self.max_steps {
            return Err(PluginError::BudgetExceeded(format!(
                "step budget of {} exceeded",
                self.max_steps
            )));
        }
        if self.steps % 4096 == 0 && self.started.elapsed().as_millis() as u64 > self.max_cpu_ms {
            return Err(PluginError::BudgetExceeded(format!(
                "cpu budget of {} ms exceeded",
                self.max_cpu_ms
            )));
        }
        Ok(())
    }

    fn run(&mut self, body: &[Stmt]) -> Result<Value, PluginError> {
        match self.exec_statements(body)? {
            Flow::Return(value) => Ok(value),
            Flow::Normal => Ok(Value::Null),
        }
    }

    fn exec_statements(&mut self, stmts: &[Stmt]) -> Result<Flow, PluginError> {
        for stmt in stmts {
            if let Flow::Return(value) = self.exec_statement(stmt)? {
                return Ok(Flow::Return(value));
            }
        }
        Ok(Flow::Normal)
    }

    fn exec_statement(&mut self, stmt: &Stmt) -> Result<Flow, PluginError> {
        self.tick()?;
        match stmt {
            Stmt::Let(name, expr) => {
                let value = self.eval(expr)?;
                self.scope.insert(name.clone(), value);
                Ok(Flow::Normal)
            }
            Stmt::Return(expr) => Ok(Flow::Return(self.eval(expr)?)),
            Stmt::If(condition, then_branch, else_branch) => {
                if truthy(&self.eval(condition)?) {
                    self.exec_statements(then_branch)
                } else if let Some(branch) = else_branch {
                    self.exec_statements(branch)
                } else {
                    Ok(Flow::Normal)
                }
            }
            Stmt::While(condition, body) => {
                loop {
                    self.tick()?;
                    if !truthy(&self.eval(condition)?) {
                        break;
                    }
                    if let Flow::Return(value) = self.exec_statements(body)? {
                        return Ok(Flow::Return(value));
                    }
                }
                Ok(Flow::Normal)
            }
            Stmt::Expr(expr) => {
                self.eval(expr)?;
                Ok(Flow::Normal)
            }
            Stmt::Block(body) => self.exec_statements(body),
        }
    }

    fn eval(&mut self, expr: &Expr) -> Result<Value, PluginError> {
        self.tick()?;
        match expr {
            Expr::Str(value) => Ok(Value::String(value.clone())),
            Expr::Num(value) => Ok(Value::Number(*value)),
            Expr::Bool(value) => Ok(Value::Bool(*value)),
            Expr::Null => Ok(Value::Null),
            Expr::Ident(name) => Ok(self.scope.get(name).cloned().unwrap_or(Value::Null)),
            Expr::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.eval(item)?);
                }
                Ok(Value::Array(out))
            }
            Expr::Object(entries) => {
                let mut map = BTreeMap::new();
                for (key, value) in entries {
                    map.insert(key.clone(), self.eval(value)?);
                }
                Ok(Value::Object(map))
            }
            Expr::Member(object, property) => {
                let base = self.eval(object)?;
                Ok(match base {
                    Value::Object(map) => map.get(property).cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                })
            }
            Expr::Unary(op, inner) => {
                let value = self.eval(inner)?;
                match op.as_str() {
                    "!" => Ok(Value::Bool(!truthy(&value))),
                    "-" => Ok(Value::Number(-value.as_f64().unwrap_or(0.0))),
                    _ => Ok(Value::Null),
                }
            }
            Expr::Binary(op, left, right) => self.eval_binary(op, left, right),
            Expr::Assign(target, value) => {
                let evaluated = self.eval(value)?;
                if let Expr::Ident(name) = target.as_ref() {
                    self.scope.insert(name.clone(), evaluated.clone());
                }
                Ok(evaluated)
            }
            Expr::Call(callee, args) => {
                let path = flatten_path(callee)?;
                let mut evaluated = Vec::with_capacity(args.len());
                for arg in args {
                    evaluated.push(self.eval(arg)?);
                }
                self.bridge.invoke_bridge(&path, &evaluated)
            }
        }
    }

    fn eval_binary(&mut self, op: &str, left: &Expr, right: &Expr) -> Result<Value, PluginError> {
        if op == "&&" {
            let left_value = self.eval(left)?;
            return if truthy(&left_value) {
                self.eval(right)
            } else {
                Ok(left_value)
            };
        }
        if op == "||" {
            let left_value = self.eval(left)?;
            return if truthy(&left_value) {
                Ok(left_value)
            } else {
                self.eval(right)
            };
        }
        let left_value = self.eval(left)?;
        let right_value = self.eval(right)?;
        Ok(eval_binary(op, &left_value, &right_value))
    }
}

fn flatten_path(expr: &Expr) -> Result<String, PluginError> {
    match expr {
        Expr::Ident(name) => Ok(name.clone()),
        Expr::Member(object, property) => {
            let base = flatten_path(object)?;
            Ok(format!("{base}.{property}"))
        }
        _ => Err(PluginError::ScriptError(
            "unsupported call target in script".to_string(),
        )),
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => *number != 0.0 && !number.is_nan(),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

fn eval_binary(op: &str, left: &Value, right: &Value) -> Value {
    match op {
        "+" => match (left, right) {
            (Value::Number(a), Value::Number(b)) => Value::Number(a + b),
            (Value::String(a), Value::String(b)) => Value::String(format!("{a}{b}")),
            _ => Value::String(format!(
                "{}{}",
                left.to_display_string(),
                right.to_display_string()
            )),
        },
        "-" => Value::Number(num(left) - num(right)),
        "*" => Value::Number(num(left) * num(right)),
        "/" => {
            let divisor = num(right);
            if divisor == 0.0 {
                Value::Null
            } else {
                Value::Number(num(left) / divisor)
            }
        }
        "==" | "===" => Value::Bool(values_equal(left, right)),
        "!=" | "!==" => Value::Bool(!values_equal(left, right)),
        "<" => Value::Bool(num(left) < num(right)),
        ">" => Value::Bool(num(left) > num(right)),
        "<=" => Value::Bool(num(left) <= num(right)),
        ">=" => Value::Bool(num(left) >= num(right)),
        _ => Value::Null,
    }
}

fn num(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.0)
}

fn values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => (a - b).abs() < f64::EPSILON,
        _ => left == right,
    }
}

/// Execute a parsed handler function against the bridge.
pub(crate) fn execute(
    function: &Function,
    bridge: &mut HostBridge,
    budget: &SandboxBudget,
    input: Value,
) -> Result<Value, PluginError> {
    let mut scope = BTreeMap::new();
    if let Some(first) = function.params.first() {
        scope.insert(first.clone(), input.clone());
    }
    scope.insert("ctx".to_string(), input);
    let mut interpreter = Interpreter::new(bridge, budget, scope);
    interpreter.run(&function.body)
}
