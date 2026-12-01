//! The request generated for an endpoint (`SPEC-0103` v7 behaviour 9): query parameters with
//! values, path variables as request variables `{{name}}`, `Content-Type` and a JSON body built
//! from the fields of the request body's type. Read from the handler's signature in the project's
//! own sources by the same kind of line reading as the scan, not by a compiler.

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;

use crate::endpoints::{Endpoint, EndpointKind, default_port};

/// A request for one endpoint, as the Endpoints window previews it and Generate Request writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GeneratedRequest {
    /// The `###` title: the handler, else methods and path.
    pub title: String,
    /// The first method of the row, `GET` for a mapping without one.
    pub method: String,
    /// The URL with the configured port, path variables as `{{name}}` and the query.
    pub url: String,
    /// Header lines (`Content-Type` when there is a body).
    pub headers: Vec<(String, String)>,
    /// The JSON body, when the handler takes one.
    pub body: Option<String>,
    /// The request variables the person has to give (path variables), in path order.
    pub variables: Vec<String>,
}

impl GeneratedRequest {
    /// The request line: `METHOD url`.
    pub fn line(&self) -> String {
        format!("{} {}", self.method, self.url)
    }

    /// The request as a block of a `.http` file, ending with a line break.
    pub fn text(&self) -> String {
        let mut out = format!("### {}\n{}\n", self.title, self.line());
        for (name, value) in &self.headers {
            out.push_str(&format!("{name}: {value}\n"));
        }
        if let Some(body) = &self.body {
            out.push('\n');
            out.push_str(body);
            out.push('\n');
        }
        out
    }
}

/// How deep the body of a type that holds other types of the project is written out.
const MAX_DEPTH: usize = 3;
/// Files larger than this are not read for types (as the scan, behaviour 1).
const MAX_FILE: u64 = 1 << 20;

/// The project's sources, read once for all requests of one listing.
pub struct RequestSources<'a> {
    root: &'a Path,
    texts: HashMap<std::path::PathBuf, Option<String>>,
    types: Option<HashMap<String, TypeDecl>>,
}

/// A type declared in the project: the language and the fields in declaration order (name and
/// type), or the constants of an enum.
#[derive(Debug, Clone)]
struct TypeDecl {
    fields: Vec<(String, String)>,
    enum_constants: Vec<String>,
    python: bool,
}

impl<'a> RequestSources<'a> {
    /// Sources of the project at `root`.
    pub fn new(root: &'a Path) -> Self {
        Self {
            root,
            texts: HashMap::new(),
            types: None,
        }
    }

    fn text(&mut self, rel: &Path) -> Option<&str> {
        let root = self.root;
        self.texts
            .entry(rel.to_path_buf())
            .or_insert_with(|| {
                let path = root.join(rel);
                if std::fs::metadata(&path).map_or(true, |m| m.len() > MAX_FILE) {
                    return None;
                }
                std::fs::read_to_string(path).ok()
            })
            .as_deref()
    }

    /// The types declared in the project's own sources (Java, Kotlin, Python), read on first use.
    fn types(&mut self) -> &HashMap<String, TypeDecl> {
        if self.types.is_none() {
            let mut types = HashMap::new();
            for rel in ferris_idea_core::OwnSources::new(self.root).files() {
                let ext = rel.extension().and_then(|e| e.to_str()).unwrap_or_default();
                if !matches!(ext, "java" | "kt" | "py") {
                    continue;
                }
                if let Some(text) = self.text(&rel) {
                    let text = text.to_owned();
                    declared_types(&text, ext, &mut types);
                }
            }
            self.types = Some(types);
        }
        self.types.as_ref().expect("read above")
    }

    /// The request for `e` (behaviour 9); `None` for a client row, whose service the scan does
    /// not know (v4 behaviour 7).
    pub fn request(&mut self, e: &Endpoint) -> Option<GeneratedRequest> {
        if e.kind == EndpointKind::Client {
            return None;
        }
        let method = e.methods.first().map_or("GET", String::as_str).to_owned();
        let (path, variables) = path_variables(&e.path);
        let params = self.parameters(e);
        let query: Vec<String> = params
            .iter()
            .filter_map(|p| match &p.role {
                Role::Query(name) => Some(format!("{name}={}", query_value(&p.ty))),
                _ => None,
            })
            .collect();
        let body_type = params.iter().find_map(|p| match &p.role {
            Role::Body => Some(p.ty.clone()),
            _ => None,
        });
        let body = body_type.map(|ty| {
            let types = self.types();
            json(&value_of(&ty, types, 0), 0)
        });
        let port = default_port(self.root, e.framework);
        let mut url = format!("http://localhost:{port}{path}");
        if !query.is_empty() {
            url.push('?');
            url.push_str(&query.join("&"));
        }
        let headers = if body.is_some() {
            vec![("Content-Type".to_owned(), "application/json".to_owned())]
        } else {
            Vec::new()
        };
        let title = if e.handler.is_empty() {
            format!("{} {}", e.method_label(), e.path).trim().to_owned()
        } else {
            e.handler.clone()
        };
        Some(GeneratedRequest {
            title,
            method,
            url,
            headers,
            body,
            variables,
        })
    }

    /// The handler's parameters with what each one is to the request.
    fn parameters(&mut self, e: &Endpoint) -> Vec<Param> {
        let name = e.handler.rsplit('.').next().unwrap_or_default().to_owned();
        if name.is_empty() {
            return Vec::new();
        }
        let ext = e
            .file
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or_default()
            .to_owned();
        let framework = e.framework;
        let takes_entity = matches!(
            e.methods.first().map(String::as_str),
            Some("POST" | "PUT" | "PATCH")
        );
        let Some(text) = self.text(&e.file) else {
            return Vec::new();
        };
        let Some(list) = parameter_list(text, e.line, &name, ext == "py") else {
            return Vec::new();
        };
        let mut out: Vec<Param> = split_top(&list)
            .into_iter()
            .filter_map(|p| match ext.as_str() {
                "java" => java_param(p, false, framework, takes_entity),
                "kt" => java_param(p, true, framework, takes_entity),
                "py" if framework == "FastAPI" => None.or_else(|| python_param(p, &e.path)),
                _ => None,
            })
            .collect();
        // FastAPI: a parameter of a type the project declares is the body; of a plain type, the
        // query (path parameters were taken out above).
        if ext == "py" {
            let types = self.types();
            for p in &mut out {
                if p.role == Role::Unknown {
                    p.role = if types.contains_key(base_type(&p.ty)) {
                        Role::Body
                    } else {
                        Role::Query(p.name.clone())
                    };
                }
            }
        }
        out.retain(|p| p.role != Role::Unknown);
        out
    }
}

/// The request for one endpoint; reads the project's sources for it. For many endpoints use one
/// [`RequestSources`].
pub fn generated_request(root: &Path, e: &Endpoint) -> Option<GeneratedRequest> {
    RequestSources::new(root).request(e)
}

/// What a handler parameter is to the request.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Role {
    Query(String),
    Body,
    /// Not decided yet (FastAPI), or nothing for the request.
    Unknown,
}

#[derive(Debug, Clone)]
struct Param {
    name: String,
    ty: String,
    role: Role,
}

/// The path with each path variable written as a request variable, and their names:
/// `/a/{id}` and `/a/{id:\d+}` (Spring, JAX-RS, FastAPI), `/a/:id` (Express, NestJS) and
/// `/a/<int:id>` (Flask) give `/a/{{id}}`.
pub fn path_variables(path: &str) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut names = Vec::new();
    let mut rest = path;
    let mut push = |name: &str, out: &mut String| {
        let name = name.trim();
        out.push_str("{{");
        out.push_str(name);
        out.push_str("}}");
        if !names.iter().any(|n: &String| n == name) {
            names.push(name.to_owned());
        }
    };
    while let Some(c) = rest.chars().next() {
        match c {
            '{' => {
                // Nested braces of a pattern (`{id:\d{3}}`) belong to the variable.
                let mut depth = 0;
                let mut end = None;
                for (i, ch) in rest.char_indices() {
                    match ch {
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                end = Some(i);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                let Some(end) = end else {
                    out.push_str(rest);
                    break;
                };
                let inner = &rest[1..end];
                let name = inner.split(':').next().unwrap_or(inner);
                push(name, &mut out);
                rest = &rest[end + 1..];
            }
            '<' if rest.contains('>') => {
                let end = rest.find('>').unwrap_or(rest.len() - 1);
                let inner = &rest[1..end];
                let name = inner.rsplit(':').next().unwrap_or(inner);
                push(name, &mut out);
                rest = &rest[end + 1..];
            }
            ':' if out.ends_with('/') => {
                let end = rest[1..]
                    .find(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
                    .map_or(rest.len(), |i| i + 1);
                push(&rest[1..end], &mut out);
                // Express's optional mark `:id?`.
                rest = rest[end..].strip_prefix('?').unwrap_or(&rest[end..]);
            }
            _ => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    (out, names)
}

/// The text between the parentheses of the declaration of `name` at or after the 0-based `line`:
/// `name(` in Java and Kotlin, `def name(` in Python; `None` when it is not found within the next
/// 60 lines or does not close.
fn parameter_list(text: &str, line: usize, name: &str, python: bool) -> Option<String> {
    let start: usize = text.split_inclusive('\n').take(line).map(str::len).sum();
    let window: String = text[start.min(text.len())..]
        .split_inclusive('\n')
        .take(60)
        .collect();
    let needle = if python {
        format!("def {name}(")
    } else {
        format!("{name}(")
    };
    let mut from = 0;
    let open = loop {
        let at = from + window[from..].find(&needle)?;
        let before = window[..at].chars().next_back();
        if before.is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '.')) {
            break at + needle.len() - 1;
        }
        from = at + needle.len();
    };
    let rest = &window[open..];
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    for (i, ch) in rest.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(rest[1..i].to_owned());
                }
            }
            _ => {}
        }
    }
    None
}

/// `s` split at the commas outside parentheses, angle brackets, brackets, braces and quotes.
fn split_top(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut start = 0;
    for (i, ch) in s.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '<' | '[' | '{' => depth += 1,
            ')' | '>' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    let last = s[start..].trim();
    if !last.is_empty() {
        out.push(last);
    }
    out.into_iter().filter(|p| !p.is_empty()).collect()
}

/// The string an annotation's arguments name: `value`/`name` (`@RequestParam(name = "q")`), else
/// a literal written without a name (`@RequestParam("q")`); `None` for `@RequestParam(required =
/// false)` and for no arguments.
fn annotation_name(args: &str) -> Option<String> {
    for part in split_top(args) {
        let (key, value) = match part.split_once('=') {
            Some((k, v)) => (k.trim(), v.trim()),
            None => ("value", part.trim()),
        };
        if matches!(key, "value" | "name") {
            let v = value.trim_matches(['"', '\'']);
            if value.starts_with(['"', '\'']) && !v.is_empty() {
                return Some(v.to_owned());
            }
        }
    }
    None
}

/// A Java or Kotlin handler parameter: its annotations decide (Spring `@RequestParam`,
/// `@RequestBody`; JAX-RS `@QueryParam`, Quarkus `@RestQuery`, a parameter without annotation of
/// a method that takes an entity; Micronaut `@QueryValue`, `@Body`).
fn java_param(p: &str, kotlin: bool, framework: &str, takes_entity: bool) -> Option<Param> {
    let mut rest = p.trim();
    let mut annotations: Vec<(String, String)> = Vec::new();
    while let Some(after) = rest.strip_prefix('@') {
        let end = after
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
            .unwrap_or(after.len());
        let name = after[..end]
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_owned();
        let mut tail = after[end..].trim_start();
        let mut args = String::new();
        if tail.starts_with('(') {
            let close = parameter_close(tail)?;
            args = tail[1..close].to_owned();
            tail = tail[close + 1..].trim_start();
        }
        annotations.push((name, args));
        rest = tail;
    }
    let rest = rest
        .trim_start_matches("final ")
        .trim_start_matches("val ")
        .trim_start_matches("var ")
        .trim();
    let (name, ty) = if kotlin {
        let (n, t) = rest.split_once(':')?;
        let t = t.split('=').next().unwrap_or(t);
        (
            n.trim().to_owned(),
            t.trim().trim_end_matches('?').to_owned(),
        )
    } else {
        let at = rest.rfind(|c: char| c.is_whitespace())?;
        (rest[at..].trim().to_owned(), rest[..at].trim().to_owned())
    };
    let named = |a: &str| annotations.iter().find(|(n, _)| n == a);
    let query = ["RequestParam", "QueryParam", "QueryValue", "RestQuery"]
        .iter()
        .find_map(|a| named(a));
    let role = if let Some((_, args)) = query {
        // A map of every parameter names none (`@RequestParam Map<String, String> all`).
        if base_type(&ty).ends_with("Map") {
            return None;
        }
        Role::Query(annotation_name(args).unwrap_or_else(|| name.clone()))
    } else if named("RequestBody").is_some() || named("Body").is_some() {
        Role::Body
    } else if framework == "JAX-RS" && annotations.is_empty() && takes_entity {
        // The entity parameter of a JAX-RS resource method has no annotation.
        Role::Body
    } else {
        return None;
    };
    Some(Param { name, ty, role })
}

/// Where the parenthesis opening at the start of `s` closes (quotes skipped).
fn parameter_close(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    for (i, ch) in s.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// A FastAPI parameter: in the path (left out), the query, the body, or not part of the request
/// (`Depends`, `Header`, `Cookie`, `Request`); the rest is decided by its type.
fn python_param(p: &str, path: &str) -> Option<Param> {
    let p = p.trim();
    if p == "self" || p.starts_with('*') {
        return None;
    }
    let (head, default) = match p.split_once('=') {
        Some((h, d)) => (h.trim(), d.trim()),
        None => (p, ""),
    };
    let (name, ty) = match head.split_once(':') {
        Some((n, t)) => (n.trim().to_owned(), t.trim().to_owned()),
        None => (head.to_owned(), String::new()),
    };
    let base = base_type(&ty);
    if [
        "Depends(",
        "Header(",
        "Cookie(",
        "Security(",
        "File(",
        "Form(",
    ]
    .iter()
    .any(|d| default.starts_with(d))
        || matches!(
            base,
            "Request" | "Response" | "BackgroundTasks" | "WebSocket" | "Session"
        )
        || path.contains(&format!("{{{name}}}"))
        || path.contains(&format!("{{{name}:"))
        || default.starts_with("Path(")
    {
        return None;
    }
    let role = if default.starts_with("Body(") {
        Role::Body
    } else if default.starts_with("Query(") {
        Role::Query(name.clone())
    } else {
        Role::Unknown
    };
    Some(Param { name, ty, role })
}

/// The type without `Optional`/`?`/`| None`, generics' arguments, `Annotated` and package:
/// `Optional<com.x.Item>` gives `Item`, `list[Item]` gives `list`.
fn base_type(ty: &str) -> &str {
    let ty = ty.trim().trim_end_matches('?');
    let ty = ty.split('|').next().unwrap_or(ty).trim();
    for wrapper in ["Optional<", "Optional[", "Annotated["] {
        if let Some(inner) = ty.strip_prefix(wrapper) {
            let inner = inner.strip_suffix(['>', ']']).unwrap_or(inner);
            return base_type(split_top(inner).first().copied().unwrap_or(inner));
        }
    }
    let ty = ty.split(['<', '[']).next().unwrap_or(ty);
    ty.rsplit('.').next().unwrap_or(ty).trim()
}

/// The first type argument: `List<Item>` gives `Item`, `list[Item]` gives `Item`, `Item[]`
/// gives `Item`.
fn element_type(ty: &str) -> Option<&str> {
    let ty = ty.trim();
    if let Some(inner) = ty.strip_suffix("[]") {
        return Some(inner);
    }
    let open = ty.find(['<', '['])?;
    let inner = &ty[open + 1..ty.len().saturating_sub(1)];
    split_top(inner).first().copied()
}

/// A value for a query parameter of type `ty`: a random value of the kind the HTTP client
/// generates on each run (SPEC-0046 behaviour 3).
fn query_value(ty: &str) -> &'static str {
    match base_type(ty) {
        "int" | "Integer" | "long" | "Long" | "short" | "Short" | "byte" | "Byte"
        | "BigInteger" | "Int" => "{{$random.integer(0, 100)}}",
        "double" | "Double" | "float" | "Float" | "BigDecimal" => "{{$random.float(0, 100)}}",
        "boolean" | "Boolean" | "bool" => "true",
        "UUID" => "{{$uuid}}",
        _ => "{{$random.alphanumeric(8)}}",
    }
}

/// A JSON value for the body.
#[derive(Debug, Clone, PartialEq)]
enum Json {
    Number,
    Bool,
    Text(String),
    Null,
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

/// The value written for a field or body of type `ty`: `0` for numbers, `false`, `""` for text
/// and dates, `[]` with one element for a list of a project type, `{}` for a map, the fields of a
/// type the project declares (the first constant of an enum), `null` for anything else.
fn value_of(ty: &str, types: &HashMap<String, TypeDecl>, depth: usize) -> Json {
    let base = base_type(ty);
    match base {
        "int" | "Integer" | "long" | "Long" | "short" | "Short" | "byte" | "Byte" | "double"
        | "Double" | "float" | "Float" | "BigDecimal" | "BigInteger" | "Number" | "Int"
        | "AtomicLong" | "AtomicInteger" => return Json::Number,
        "boolean" | "Boolean" | "bool" => return Json::Bool,
        "String" | "CharSequence" | "char" | "Character" | "Char" | "str" | "UUID" | "URI"
        | "URL" | "LocalDate" | "LocalDateTime" | "LocalTime" | "Instant" | "OffsetDateTime"
        | "ZonedDateTime" | "Date" | "Duration" | "date" | "datetime" | "EmailStr" | "HttpUrl" => {
            return Json::Text(String::new());
        }
        "Map" | "HashMap" | "LinkedHashMap" | "MutableMap" | "dict" | "Dict" | "JsonNode"
        | "ObjectNode" => return Json::Object(Vec::new()),
        "List" | "ArrayList" | "Set" | "HashSet" | "LinkedHashSet" | "Collection" | "Iterable"
        | "MutableList" | "MutableSet" | "Array" | "list" | "set" | "List_" | "Sequence" => {
            return match element_type(ty) {
                Some(inner) if types.contains_key(base_type(inner)) && depth < MAX_DEPTH => {
                    Json::Array(vec![value_of(inner, types, depth + 1)])
                }
                _ => Json::Array(Vec::new()),
            };
        }
        _ => {}
    }
    if ty.trim().ends_with("[]") {
        return Json::Array(Vec::new());
    }
    match types.get(base) {
        Some(t) if !t.enum_constants.is_empty() => Json::Text(t.enum_constants[0].clone()),
        Some(t) if depth < MAX_DEPTH => Json::Object(
            t.fields
                .iter()
                .map(|(n, ft)| {
                    let v = if t.python && ft.contains("None") && !ft.contains('[') {
                        value_of(ft.split('|').next().unwrap_or(ft), types, depth + 1)
                    } else {
                        value_of(ft, types, depth + 1)
                    };
                    (n.clone(), v)
                })
                .collect(),
        ),
        Some(_) => Json::Object(Vec::new()),
        None => Json::Null,
    }
}

/// `value` as JSON with two spaces per level.
fn json(value: &Json, indent: usize) -> String {
    let pad = "  ".repeat(indent + 1);
    let end = "  ".repeat(indent);
    match value {
        Json::Number => "0".to_owned(),
        Json::Bool => "false".to_owned(),
        Json::Null => "null".to_owned(),
        Json::Text(t) => serde_json::to_string(t).unwrap_or_else(|_| "\"\"".to_owned()),
        Json::Array(items) if items.is_empty() => "[]".to_owned(),
        Json::Object(fields) if fields.is_empty() => "{}".to_owned(),
        Json::Array(items) => {
            let inner: Vec<String> = items
                .iter()
                .map(|v| format!("{pad}{}", json(v, indent + 1)))
                .collect();
            format!("[\n{}\n{end}]", inner.join(",\n"))
        }
        Json::Object(fields) => {
            let inner: Vec<String> = fields
                .iter()
                .map(|(n, v)| {
                    let key = serde_json::to_string(n).unwrap_or_default();
                    format!("{pad}{key}: {}", json(v, indent + 1))
                })
                .collect();
            format!("{{\n{}\n{end}}}", inner.join(",\n"))
        }
    }
}

/// The classes, records, enums and Kotlin data classes of a Java or Kotlin file, and the
/// classes of a Python file, with their fields.
fn declared_types(text: &str, ext: &str, out: &mut HashMap<String, TypeDecl>) {
    if ext == "py" {
        python_types(text, out);
        return;
    }
    let kotlin = ext == "kt";
    let code = strip_comments(text);
    let bytes = code.as_bytes();
    for keyword in ["class ", "record ", "enum ", "interface "] {
        let mut from = 0;
        while let Some(found) = code[from..].find(keyword) {
            let at = from + found;
            from = at + keyword.len();
            let before = code[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                continue;
            }
            let rest = &code[at + keyword.len()..];
            let name_end = rest
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            let name = rest[..name_end].to_owned();
            if name.is_empty() || !name.starts_with(|c: char| c.is_uppercase()) {
                continue;
            }
            let after = &rest[name_end..];
            let after_generics = skip_generics(after);
            let mut decl = TypeDecl {
                fields: Vec::new(),
                enum_constants: Vec::new(),
                python: false,
            };
            // Record components and Kotlin constructor properties.
            if after_generics.trim_start().starts_with('(') {
                let open = after_generics.find('(').unwrap_or(0);
                if let Some(close) = parameter_close(&after_generics[open..]) {
                    for part in split_top(&after_generics[open + 1..open + close]) {
                        if let Some(f) = component(part, kotlin) {
                            decl.fields.push(f);
                        }
                    }
                }
            }
            // The body: fields at its first level, or an enum's constants.
            let body_at = at + keyword.len() + name_end + (after.len() - after_generics.len());
            if let Some(open) = code[body_at..].find('{').map(|i| body_at + i)
                && code[body_at..open].find(';').is_none()
            {
                let body = body_of(&code[open..]);
                if keyword == "enum " {
                    decl.enum_constants = enum_constants(body);
                } else if keyword != "interface " && !kotlin {
                    decl.fields.extend(java_fields(body));
                } else if !kotlin {
                    // Interfaces have no instance fields.
                } else {
                    decl.fields.extend(kotlin_fields(body));
                }
            }
            let _ = bytes;
            if keyword != "interface " {
                out.entry(name).or_insert(decl);
            }
        }
    }
}

/// `s` without `<…>` at its start.
fn skip_generics(s: &str) -> &str {
    let t = s.trim_start();
    if !t.starts_with('<') {
        return s;
    }
    let mut depth = 0;
    for (i, ch) in t.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    return &t[i + 1..];
                }
            }
            _ => {}
        }
    }
    s
}

/// The text inside the braces opening at the start of `s`.
fn body_of(s: &str) -> &str {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    for (i, ch) in s.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &s[1..i];
                }
            }
            _ => {}
        }
    }
    s.get(1..).unwrap_or_default()
}

/// `text` with `//` and `/* */` comments replaced by spaces (strings kept).
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut quote: Option<char> = None;
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() {
                    out.push(n);
                }
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"' | '\'', _) => {
                quote = Some(c);
                out.push(c);
            }
            ('/', Some('/')) => {
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut last = ' ';
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                    }
                    if last == '*' && n == '/' {
                        break;
                    }
                    last = n;
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// A record component or Kotlin constructor property: `@Ann Type name` / `val name: Type`.
fn component(part: &str, kotlin: bool) -> Option<(String, String)> {
    let mut rest = part.trim();
    while let Some(after) = rest.strip_prefix('@') {
        let end = after
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
            .unwrap_or(after.len());
        let mut tail = after[end..].trim_start();
        if tail.starts_with('(') {
            let close = parameter_close(tail)?;
            tail = tail[close + 1..].trim_start();
        }
        rest = tail;
    }
    if kotlin {
        // Only `val`/`var` parameters are properties.
        let rest = [
            "private ",
            "public ",
            "internal ",
            "protected ",
            "override ",
        ]
        .iter()
        .fold(rest, |r, m| r.trim_start_matches(m));
        let rest = rest
            .strip_prefix("val ")
            .or_else(|| rest.strip_prefix("var "))?;
        let (n, t) = rest.split_once(':')?;
        let t = t.split('=').next().unwrap_or(t).trim();
        return Some((n.trim().to_owned(), t.to_owned()));
    }
    let at = rest.rfind(|c: char| c.is_whitespace())?;
    Some((rest[at..].trim().to_owned(), rest[..at].trim().to_owned()))
}

/// The instance fields at the first level of a Java class body: `private String name;`,
/// `public long id = 0;`; static fields, methods and nested types left out.
fn java_fields(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut statement = String::new();
    for ch in body.chars() {
        match ch {
            '{' => {
                depth += 1;
                statement.clear();
            }
            '}' => {
                depth = depth.saturating_sub(1);
                statement.clear();
            }
            ';' if depth == 0 => {
                if let Some(f) = java_field(&statement) {
                    out.push(f);
                }
                statement.clear();
            }
            _ if depth == 0 => statement.push(ch),
            _ => {}
        }
    }
    out
}

fn java_field(statement: &str) -> Option<(String, String)> {
    let s = statement.split('=').next()?.trim();
    if s.contains('(') || s.is_empty() {
        return None;
    }
    let mut words: Vec<&str> = Vec::new();
    for w in s.split_whitespace() {
        if w.starts_with('@') {
            continue;
        }
        match w {
            "static" | "abstract" | "import" | "package" | "return" => return None,
            "private" | "public" | "protected" | "final" | "transient" | "volatile" => {}
            _ => words.push(w),
        }
    }
    if words.len() < 2 {
        return None;
    }
    let name = words.last()?.to_string();
    let ty = words[..words.len() - 1].join(" ");
    name.chars()
        .all(|c| c.is_alphanumeric() || c == '_')
        .then_some((name, ty))
}

/// `val`/`var` properties at the first level of a Kotlin class body.
fn kotlin_fields(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    for line in body.lines() {
        let t = line.trim();
        if depth == 0
            && let Some(f) = component(t, true)
        {
            out.push(f);
        }
        depth += t.matches('{').count();
        depth = depth.saturating_sub(t.matches('}').count());
    }
    out
}

/// The constants of an enum body, up to the first `;`.
fn enum_constants(body: &str) -> Vec<String> {
    let head = body.split(';').next().unwrap_or(body);
    split_top(head)
        .into_iter()
        .filter_map(|c| {
            let name: String = c
                .trim_start_matches(|ch: char| ch == '@' || ch.is_whitespace())
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
                .collect();
            (!name.is_empty()).then_some(name)
        })
        .collect()
}

/// Python classes with annotated fields at their first level (Pydantic models, dataclasses), and
/// `Enum` subclasses with their constants.
fn python_types(text: &str, out: &mut HashMap<String, TypeDecl>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let Some(rest) = line.strip_prefix("class ") else {
            i += 1;
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        let is_enum = rest.contains("Enum)") || rest.contains("Enum,");
        let mut decl = TypeDecl {
            fields: Vec::new(),
            enum_constants: Vec::new(),
            python: true,
        };
        i += 1;
        let mut indent: Option<usize> = None;
        while i < lines.len() {
            let l = lines[i];
            if l.trim().is_empty() || l.trim_start().starts_with('#') {
                i += 1;
                continue;
            }
            let lead = l.len() - l.trim_start().len();
            if lead == 0 {
                break;
            }
            let level = *indent.get_or_insert(lead);
            if lead == level {
                let t = l.trim();
                if is_enum {
                    if let Some((n, _)) = t.split_once('=') {
                        decl.enum_constants.push(n.trim().to_owned());
                    }
                } else if let Some((n, ty)) = t.split_once(':')
                    && !n.contains(['(', ' '])
                    && !t.starts_with("def ")
                    && !t.starts_with("class ")
                    && n != "model_config"
                {
                    let ty = ty.split('=').next().unwrap_or(ty).trim();
                    decl.fields.push((n.trim().to_owned(), ty.to_owned()));
                }
            }
            i += 1;
        }
        if !name.is_empty() {
            out.entry(name).or_insert(decl);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn project(files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "ferris-idea-endpoint-request-{}-{}",
            std::process::id(),
            files.len() + files.iter().map(|f| f.1.len()).sum::<usize>()
        ));
        let _ = std::fs::remove_dir_all(&root);
        for (path, text) in files {
            let p = root.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        root
    }

    fn requests(root: &Path) -> Vec<(String, String)> {
        let rows = crate::endpoints::project_endpoints(root);
        let mut sources = RequestSources::new(root);
        rows.iter()
            .filter_map(|e| Some((e.row_text(), sources.request(e)?.text())))
            .collect()
    }

    #[test]
    fn path_variables_of_every_framework() {
        assert_eq!(
            path_variables("/api/products/{id}"),
            ("/api/products/{{id}}".to_owned(), vec!["id".to_owned()])
        );
        assert_eq!(
            path_variables("/a/{id:\\d{3}}/b/{name}").0,
            "/a/{{id}}/b/{{name}}"
        );
        assert_eq!(
            path_variables("/users/:uid/posts/:pid?").0,
            "/users/{{uid}}/posts/{{pid}}"
        );
        assert_eq!(
            path_variables("/items/<int:item_id>").0,
            "/items/{{item_id}}"
        );
        assert_eq!(path_variables("/a/{id}/b/{id}").1, vec!["id".to_owned()]);
        assert_eq!(path_variables("/plain/path").0, "/plain/path");
    }

    #[test]
    fn spring_query_path_and_body() {
        let root = project(&[
            (
                "src/main/java/shop/ProductController.java",
                "package shop;\n\
                 @RestController\n\
                 @RequestMapping(\"/api/products\")\n\
                 public class ProductController {\n\
                 \x20   @GetMapping(\"/{id}\")\n\
                 \x20   public Product one(@PathVariable(\"id\") long id) { return null; }\n\
                 \x20   @RequestMapping(value = \"/search\", method = RequestMethod.GET)\n\
                 \x20   public List<Product> search(@RequestParam String q,\n\
                 \x20           @RequestParam(name = \"size\", defaultValue = \"10\") int size,\n\
                 \x20           @RequestParam Map<String, String> rest) { return null; }\n\
                 \x20   @PutMapping(value = {\"/{id}\"})\n\
                 \x20   public Product update(\n\
                 \x20           @PathVariable(\"id\") long id,\n\
                 \x20           @RequestBody Product product) { return null; }\n\
                 \x20   @RequestMapping(path = \"/bulk\", method = {RequestMethod.POST})\n\
                 \x20   public void bulk(@RequestBody List<Product> all) {}\n\
                 }\n",
            ),
            (
                "src/main/java/shop/Product.java",
                "package shop;\n\
                 public class Product {\n\
                 \x20   public static final int MAX = 3;\n\
                 \x20   public long id;\n\
                 \x20   private String name; // shown\n\
                 \x20   public long priceCents = 0;\n\
                 \x20   private Category category;\n\
                 \x20   private List<String> tags;\n\
                 \x20   public String label() { return name; }\n\
                 }\n",
            ),
            (
                "src/main/java/shop/Category.java",
                "package shop;\npublic enum Category { TOOLS, FOOD; }\n",
            ),
            (
                "src/main/resources/application.properties",
                "server.port=8085\n",
            ),
        ]);
        let got = requests(&root);
        let find = |prefix: &str| {
            got.iter()
                .find(|(row, _)| row.starts_with(prefix))
                .map(|(_, t)| t.clone())
                .unwrap_or_else(|| panic!("{prefix} in {got:?}"))
        };
        assert_eq!(
            find("GET /api/products/search"),
            "### ProductController.search\n\
             GET http://localhost:8085/api/products/search?q={{$random.alphanumeric(8)}}&size={{$random.integer(0, 100)}}\n"
        );
        assert_eq!(
            find("GET /api/products/{id}"),
            "### ProductController.one\nGET http://localhost:8085/api/products/{{id}}\n"
        );
        assert_eq!(
            find("PUT /api/products/{id}"),
            "### ProductController.update\n\
             PUT http://localhost:8085/api/products/{{id}}\n\
             Content-Type: application/json\n\
             \n\
             {\n  \"id\": 0,\n  \"name\": \"\",\n  \"priceCents\": 0,\n  \"category\": \"TOOLS\",\n  \"tags\": []\n}\n"
        );
        assert!(
            find("POST /api/products/bulk").contains("\n[\n  {\n    \"id\": 0,"),
            "{got:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn jaxrs_micronaut_kotlin_and_fastapi() {
        let root = project(&[
            (
                "src/main/java/lib/BookResource.java",
                "@Path(\"/books\")\n\
                 public class BookResource {\n\
                 \x20   @GET\n\
                 \x20   public List<Book> find(@QueryParam(\"title\") String title, @Context UriInfo info) { return null; }\n\
                 \x20   @POST\n\
                 \x20   public Response add(Book book) { return null; }\n\
                 }\n",
            ),
            (
                "src/main/java/lib/Book.java",
                "public record Book(String isbn, @JsonProperty(\"t\") String title, int year) {}\n",
            ),
            (
                "src/main/kotlin/notes/NoteController.kt",
                "@Controller(\"/notes\")\n\
                 class NoteController {\n\
                 \x20   @Get(\"/\")\n\
                 \x20   fun list(@QueryValue limit: Int?): List<Note> = emptyList()\n\
                 \x20   @Post(\"/\")\n\
                 \x20   fun add(@Body note: Note): Note = note\n\
                 }\n\
                 data class Note(val id: Long, val text: String, val done: Boolean = false)\n",
            ),
            (
                "app/main.py",
                "from fastapi import FastAPI, Depends\n\
                 from pydantic import BaseModel\n\
                 app = FastAPI()\n\
                 class Item(BaseModel):\n\
                 \x20   name: str\n\
                 \x20   price: float = 0\n\
                 \x20   tags: list[str] = []\n\
                 @app.put(\"/items/{item_id}\")\n\
                 async def update_item(item_id: int, item: Item, q: str | None = None, db = Depends(get_db)):\n\
                 \x20   return item\n",
            ),
        ]);
        let got = requests(&root);
        let text = |prefix: &str| {
            got.iter()
                .find(|(row, _)| row.starts_with(prefix))
                .map(|(_, t)| t.clone())
                .unwrap_or_else(|| panic!("{prefix} in {got:?}"))
        };
        assert_eq!(
            text("GET /books"),
            "### BookResource.find\nGET http://localhost:8080/books?title={{$random.alphanumeric(8)}}\n"
        );
        assert!(
            text("POST /books").ends_with(
                "Content-Type: application/json\n\n{\n  \"isbn\": \"\",\n  \"title\": \"\",\n  \"year\": 0\n}\n"
            ),
            "{got:?}"
        );
        assert!(
            text("GET /notes").contains("?limit={{$random.integer(0, 100)}}"),
            "{got:?}"
        );
        assert!(
            text("POST /notes")
                .ends_with("{\n  \"id\": 0,\n  \"text\": \"\",\n  \"done\": false\n}\n"),
            "{got:?}"
        );
        assert_eq!(
            text("PUT /items/{item_id}"),
            "### update_item\n\
             PUT http://localhost:8000/items/{{item_id}}?q={{$random.alphanumeric(8)}}\n\
             Content-Type: application/json\n\
             \n\
             {\n  \"name\": \"\",\n  \"price\": 0,\n  \"tags\": []\n}\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
