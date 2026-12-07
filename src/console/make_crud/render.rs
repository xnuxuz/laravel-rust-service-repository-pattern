use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use laravel::time::Dates;

use super::frontend;
use super::spec::{CrudSpec, Field, FieldType, rust_ident, rust_string};

struct FileChange {
    path: PathBuf,
    content: String,
    create_new: bool,
}

pub(super) fn generate(root: &Path, spec: &CrudSpec) -> laravel::Result<Vec<PathBuf>> {
    generate_at(root, spec, &migration_timestamp())
}

fn migration_timestamp() -> String {
    laravel::now().format("%Y_%m_%d_%H%M%S%f")
}

pub(in crate::console) fn generate_at(root: &Path, spec: &CrudSpec, timestamp: &str) -> laravel::Result<Vec<PathBuf>> {
    if !root.join("Cargo.toml").is_file() {
        return Err(error(
            "run this command from the Laravel for Rust project root (Cargo.toml was not found)",
        ));
    }

    if table_has_migration(root, &spec.table)? {
        return Err(error(format!(
            "table `{}` already has a migration; choose another entity or add columns with a new migration",
            spec.table
        )));
    }

    let changes = render_changes(root, spec, timestamp)?;
    preflight(&changes)?;

    for change in changes.iter().filter(|change| change.create_new) {
        write_new(change)?;
    }

    for change in changes.iter().filter(|change| !change.create_new) {
        fs::write(&change.path, change.content.as_bytes())?;
    }

    Ok(changes.into_iter().map(|change| change.path).collect())
}

pub(in crate::console) fn generate_view(root: &Path, spec: &CrudSpec) -> laravel::Result<Vec<PathBuf>> {
    for required in [
        format!("src/models/{}.rs", spec.model_module),
        format!("src/inputs/{}.rs", spec.model_module),
        format!("src/repositories/{}.rs", spec.model_module),
        format!("src/services/{}.rs", spec.model_module),
        format!("src/http/handlers/{}.rs", spec.handler_module),
    ] {
        if !root.join(&required).is_file() {
            return Err(error(format!(
                "cannot add views: backend file `{required}` was not found"
            )));
        }
    }

    let handler_path = root.join(format!("src/http/handlers/{}.rs", spec.handler_module));
    let handler = fs::read_to_string(&handler_path)?;
    let expected_json = render_handler_mode(spec, false);
    let expected_view = render_handler_mode(spec, true);
    let compact_handler = compact_code(&handler);
    let handler_upgrade = if compact_handler == compact_code(&expected_view) {
        None
    } else if compact_handler == compact_code(&expected_json) {
        Some(expected_view)
    } else {
        return Err(error(format!(
            "refusing to modify {} because it contains custom changes; restore the generated handler or upgrade it manually",
            handler_path.display()
        )));
    };

    let routes_path = root.join("src/routes/web.rs");
    let routes = fs::read_to_string(&routes_path)?;
    let route_lines = render_route_lines(spec);
    let updated_routes = insert_route_lines(&routes, &route_lines)?;

    let page_changes: Vec<FileChange> = frontend::render_pages(spec)
        .into_iter()
        .map(|(path, content)| new_file(root, path, content))
        .collect();
    preflight(&page_changes)?;

    let mut written = Vec::new();
    for change in &page_changes {
        write_new(change)?;
        written.push(change.path.clone());
    }

    if let Some(handler) = handler_upgrade {
        fs::write(&handler_path, handler)?;
        written.push(handler_path);
    }

    if let Some(routes) = updated_routes {
        fs::write(&routes_path, routes)?;
        written.push(routes_path);
    }

    Ok(written)
}

fn compact_code(content: &str) -> String {
    content.chars().filter(|character| !character.is_whitespace()).collect()
}

fn render_changes(root: &Path, spec: &CrudSpec, timestamp: &str) -> laravel::Result<Vec<FileChange>> {
    let mut changes = Vec::new();

    changes.push(new_file(
        root,
        format!("src/models/{}.rs", spec.model_module),
        render_model(spec),
    ));
    changes.push(new_file(
        root,
        format!("src/inputs/{}.rs", spec.model_module),
        render_input(spec),
    ));
    changes.push(new_file(
        root,
        format!("src/repositories/{}.rs", spec.model_module),
        render_repository(spec),
    ));
    changes.push(new_file(
        root,
        format!("src/services/{}.rs", spec.model_module),
        render_service(spec),
    ));
    changes.push(new_file(
        root,
        format!("src/http/handlers/{}.rs", spec.handler_module),
        render_handler(spec),
    ));

    changes.push(new_file(
        root,
        format!("database/migrations/{timestamp}_create_{}_table.rs", spec.table),
        render_migration(spec),
    ));

    if spec.use_view {
        for (path, content) in frontend::render_pages(spec) {
            changes.push(new_file(root, path, content));
        }
    }

    update_module_file(
        root,
        "src/inputs/mod.rs",
        &[format!("pub mod {};", spec.model_module)],
        &mut changes,
    )?;
    update_module_file(
        root,
        "src/repositories/mod.rs",
        &[format!("pub mod {};", spec.model_module)],
        &mut changes,
    )?;
    update_module_file(
        root,
        "src/services/mod.rs",
        &[format!("pub mod {};", spec.model_module)],
        &mut changes,
    )?;
    update_module_file(
        root,
        "src/models/mod.rs",
        &[
            format!("mod {};", spec.model_module),
            format!("pub use {}::{};", spec.model_module, spec.model),
        ],
        &mut changes,
    )?;
    update_module_file(
        root,
        "src/http/handlers/mod.rs",
        &[format!("pub mod {};", spec.handler_module)],
        &mut changes,
    )?;
    update_module_file(
        root,
        "src/lib.rs",
        &[
            "pub mod inputs;".to_owned(),
            "pub mod repositories;".to_owned(),
            "pub mod services;".to_owned(),
        ],
        &mut changes,
    )?;

    let routes_path = root.join("src/routes/web.rs");
    let routes = match fs::read_to_string(&routes_path) {
        Ok(content) => Some(content),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let route_lines = render_route_lines(spec);
    let updated_routes = match routes {
        Some(content) => insert_route_lines(&content, &route_lines)?,
        None => Some(render_routes_file(&route_lines)),
    };

    if let Some(content) = updated_routes {
        let create_new = !routes_path.exists();
        changes.push(FileChange {
            path: routes_path,
            content,
            create_new,
        });
    }

    Ok(changes)
}

fn render_model(spec: &CrudSpec) -> String {
    let mut output = String::new();

    if spec.fields.iter().any(|field| field.kind == FieldType::Password) {
        output.push_str("use laravel::hash::PasswordHash;\n");
    }

    output.push_str("use laravel::model::model;\n");

    if spec.fields.iter().any(|field| field.kind == FieldType::Decimal) {
        output.push_str("use laravel::numeric::Decimal;\n");
    }

    let uuid = spec.fields.iter().any(|field| field.kind == FieldType::Uuid);
    let ulid = spec.fields.iter().any(|field| field.kind == FieldType::Ulid);
    if uuid || ulid {
        match (uuid, ulid) {
            (true, true) => output.push_str("use laravel::str::{Ulid, Uuid};\n"),
            (true, false) => output.push_str("use laravel::str::Uuid;\n"),
            (false, true) => output.push_str("use laravel::str::Ulid;\n"),
            (false, false) => {}
        }
    }

    let date = spec.fields.iter().any(|field| field.kind == FieldType::Date);
    let timestamp = spec.fields.iter().any(|field| field.kind == FieldType::Timestamp);
    match (date, timestamp) {
        (true, true) => output.push_str("use laravel::time::{Timestamp, civil::Date};\n"),
        (true, false) => output.push_str("use laravel::time::civil::Date;\n"),
        (false, true) => output.push_str("use laravel::time::Timestamp;\n"),
        (false, false) => {}
    }

    output.push_str(&format!("\n#[model(table = {})]\n", rust_string(&spec.table)));
    output.push_str(&format!("pub struct {} {{\n", spec.model));
    output.push_str("    pub id: u64,\n");

    for field in &spec.fields {
        if field.kind == FieldType::Password {
            output.push_str("    #[serde(skip)]\n");
        }

        output.push_str(&format!("    pub {}: {},\n", field.ident(), field.model_type()));
    }

    output.push_str("    pub created_at: Timestamp,\n");
    output.push_str("    pub updated_at: Timestamp,\n");
    output.push_str("}\n");

    if !date && !timestamp {
        output.insert_str(0, "use laravel::time::Timestamp;\n");
    }

    output
}

fn render_input(spec: &CrudSpec) -> String {
    let mut output = String::new();

    if spec.fields.iter().any(|field| field.kind == FieldType::Password) {
        output.push_str("use laravel::hash::Password;\n");
    }

    output.push_str("use laravel::validation::Sometimes;\n");

    let decimal = spec.fields.iter().any(|field| field.kind == FieldType::Decimal);
    let uuid = spec.fields.iter().any(|field| field.kind == FieldType::Uuid);
    let ulid = spec.fields.iter().any(|field| field.kind == FieldType::Ulid);
    let date = spec.fields.iter().any(|field| field.kind == FieldType::Date);
    let timestamp = spec.fields.iter().any(|field| field.kind == FieldType::Timestamp);

    if decimal {
        output.push_str("use laravel::numeric::Decimal;\n");
    }

    if uuid || ulid {
        match (uuid, ulid) {
            (true, true) => output.push_str("use laravel::str::{Ulid, Uuid};\n"),
            (true, false) => output.push_str("use laravel::str::Uuid;\n"),
            (false, true) => output.push_str("use laravel::str::Ulid;\n"),
            (false, false) => {}
        }
    }

    match (date, timestamp) {
        (true, true) => output.push_str("use laravel::time::{Timestamp, civil::Date};\n"),
        (true, false) => output.push_str("use laravel::time::civil::Date;\n"),
        (false, true) => output.push_str("use laravel::time::Timestamp;\n"),
        (false, false) => {}
    }

    output.push_str(&format!("\n#[laravel::input(fills = crate::models::{})]\n", spec.model));
    output.push_str("#[validate(anyone)]\n");
    output.push_str(&format!("pub struct {}Input {{\n", spec.model));
    render_input_fields(&mut output, spec, false);
    output.push_str("}\n\n");

    output.push_str(&format!("#[laravel::input(fills = crate::models::{})]\n", spec.model));
    output.push_str("#[validate(anyone)]\n");
    output.push_str(&format!("pub struct Update{}Input {{\n", spec.model));
    render_input_fields(&mut output, spec, true);
    output.push_str("}\n");

    output
}

fn render_input_fields(output: &mut String, spec: &CrudSpec, update: bool) {
    for field in &spec.fields {
        if field.kind == FieldType::Password && (update || field.optional) {
            output.push_str("    #[fill(skip)]\n");
        }

        if !update && field.kind == FieldType::Boolean && !field.optional {
            output.push_str("    #[serde(default)]\n");
        }

        let rules = field.validation_rules(update);
        if !rules.is_empty() {
            output.push_str(&format!("    #[validate({})]\n", rules.join(", ")));
        }

        output.push_str(&format!("    pub {}: {},\n", field.ident(), field.input_type(update)));
    }
}

fn render_repository(spec: &CrudSpec) -> String {
    let model = &spec.model;
    let module = &spec.model_module;
    let parameter = rust_ident(&spec.parameter);
    let optional_passwords: Vec<&Field> = spec
        .fields
        .iter()
        .filter(|field| field.kind == FieldType::Password && field.optional)
        .collect();
    let mut output = String::new();

    output.push_str("use laravel::model::{create, update};\n");
    if spec
        .fields
        .iter()
        .any(|field| field.kind == FieldType::Password && field.optional)
    {
        output.push_str("use laravel::hash::PasswordHash;\n");
    }
    output.push('\n');
    output.push_str(&format!(
        "use crate::inputs::{module}::{{{}Input, Update{}Input}};\n",
        model, model
    ));
    output.push_str(&format!("use crate::models::{model};\n\n"));
    output.push_str(&format!("pub struct {model}Repository;\n\n"));
    output.push_str(&format!("impl {model}Repository {{\n"));

    output.push_str(&format!(
        "    pub async fn all(&self) -> laravel::Result<Vec<{model}>> {{\n"
    ));
    output.push_str(&format!(
        "        {model}::query().latest({model}::created_at).get().await\n"
    ));
    output.push_str("    }\n\n");

    output.push_str(&format!(
        "    pub async fn find(&self, id: u64) -> laravel::Result<{model}> {{\n"
    ));
    output.push_str(&format!("        {model}::find_or_fail(id).await\n"));
    output.push_str("    }\n\n");

    output.push_str(&format!(
        "    pub async fn create(&self, {create_input}: {model}Input) -> laravel::Result<{model}> {{\n",
        create_input = if optional_passwords.is_empty() {
            "input"
        } else {
            "mut input"
        }
    ));
    if optional_passwords.is_empty() {
        output.push_str(&format!("        create!({model} {{ ..input }}).await\n"));
    } else {
        output.push_str(&format!(
            "        let mut {parameter} = create!({model} {{ ..&input }}).await?;\n"
        ));
        for field in optional_passwords {
            let ident = field.ident();
            output.push_str(&format!("        if let Some(password) = input.{ident}.take() {{\n"));
            output.push_str(&format!(
                "            update!({parameter} {{ {ident}: password }}).await?;\n"
            ));
            output.push_str("        }\n");
        }
        output.push_str(&format!("        Ok({parameter})\n"));
    }
    output.push_str("    }\n\n");

    output.push_str(&format!(
        "    pub async fn update(&self, mut {parameter}: {model}, input: Update{model}Input) -> laravel::Result<{model}> {{\n"
    ));
    output.push_str(&format!("        update!({parameter} {{ ..&input }}).await?;\n"));

    for field in spec.fields.iter().filter(|field| field.kind == FieldType::Password) {
        let ident = field.ident();
        output.push_str(&format!(
            "\n        if let laravel::validation::Sometimes::Present(password) = input.{ident} {{\n"
        ));
        output.push_str("            if let Some(password) = password {\n");
        output.push_str(&format!(
            "                update!({parameter} {{ {ident}: password }}).await?;\n"
        ));
        output.push_str("            }");

        if field.optional {
            output.push_str(" else {\n");
            output.push_str(&format!(
                "                update!({parameter} {{ {ident}: None::<PasswordHash> }}).await?;\n"
            ));
            output.push_str("            }");
        }

        output.push_str("\n        }\n");
    }

    output.push_str(&format!("\n        Ok({parameter})\n"));
    output.push_str("    }\n\n");

    output.push_str(&format!(
        "    pub async fn delete(&self, {parameter}: {model}) -> laravel::Result<()> {{\n"
    ));
    output.push_str(&format!("        {parameter}.delete().await?;\n"));
    output.push_str("        Ok(())\n");
    output.push_str("    }\n");
    output.push_str("}\n");

    output
}

fn render_service(spec: &CrudSpec) -> String {
    let model = &spec.model;
    let module = &spec.model_module;
    let parameter = rust_ident(&spec.parameter);
    let mut output = String::new();

    output.push_str(&format!(
        "use crate::inputs::{module}::{{{}Input, Update{}Input}};\n",
        model, model
    ));
    output.push_str(&format!("use crate::models::{model};\n"));
    output.push_str(&format!("use crate::repositories::{module}::{model}Repository;\n\n"));
    output.push_str(&format!("pub struct {model}Service {{\n"));
    output.push_str(&format!("    repository: {model}Repository,\n"));
    output.push_str("}\n\n");
    output.push_str(&format!("impl Default for {model}Service {{\n"));
    output.push_str("    fn default() -> Self {\n");
    output.push_str("        Self {\n");
    output.push_str(&format!("            repository: {model}Repository,\n"));
    output.push_str("        }\n");
    output.push_str("    }\n");
    output.push_str("}\n\n");
    output.push_str(&format!("impl {model}Service {{\n"));

    output.push_str(&format!(
        "    pub async fn all(&self) -> laravel::Result<Vec<{model}>> {{\n"
    ));
    output.push_str("        self.repository.all().await\n");
    output.push_str("    }\n\n");

    output.push_str(&format!(
        "    pub async fn find(&self, id: u64) -> laravel::Result<{model}> {{\n"
    ));
    output.push_str("        self.repository.find(id).await\n");
    output.push_str("    }\n\n");

    output.push_str(&format!(
        "    pub async fn create(&self, input: {model}Input) -> laravel::Result<{model}> {{\n"
    ));
    output.push_str("        self.repository.create(input).await\n");
    output.push_str("    }\n\n");

    output.push_str(&format!(
        "    pub async fn update(&self, {parameter}: {model}, input: Update{model}Input) -> laravel::Result<{model}> {{\n"
    ));
    output.push_str(&format!("        self.repository.update({parameter}, input).await\n"));
    output.push_str("    }\n\n");

    output.push_str(&format!(
        "    pub async fn delete(&self, {parameter}: {model}) -> laravel::Result<()> {{\n"
    ));
    output.push_str(&format!("        self.repository.delete({parameter}).await\n"));
    output.push_str("    }\n");
    output.push_str("}\n");

    output
}

fn render_handler(spec: &CrudSpec) -> String {
    render_handler_mode(spec, spec.use_view)
}

fn render_handler_mode(spec: &CrudSpec, use_view: bool) -> String {
    let model = &spec.model;
    let module = &spec.model_module;
    let parameter = rust_ident(&spec.parameter);
    let mut output = String::new();

    if use_view {
        output.push_str("use laravel::inertia::{self, Page, props};\n");
    }

    output.push_str("use laravel::prelude::*;\n\n");
    output.push_str(&format!(
        "use crate::inputs::{module}::{{{}Input, Update{}Input}};\n",
        model, model
    ));
    output.push_str(&format!("use crate::models::{model};\n"));
    output.push_str(&format!("use crate::services::{module}::{model}Service;\n\n"));

    if use_view {
        output.push_str(&format!(
            "pub async fn index() -> laravel::Result<Page> {{\n    let service = {model}Service::default();\n    let items = service.all().await?;\n\n    Ok(inertia::render(\"{model}/Index\", props! {{ items }}))\n}}\n\n"
        ));
        output.push_str(&format!(
            "pub async fn create() -> Page {{\n    inertia::render(\"{model}/Create\", ())\n}}\n\n"
        ));
        output.push_str(&format!(
            "pub async fn show({parameter}: {model}) -> Page {{\n    inertia::render(\"{model}/Show\", props! {{ item => {parameter} }})\n}}\n\n"
        ));
        output.push_str(&format!(
            "pub async fn store(Valid(input): Valid<{model}Input>) -> laravel::Result<Redirect> {{\n    let service = {model}Service::default();\n    let {parameter} = service.create(input).await?;\n\n    Ok(redirect!(show, &{parameter}))\n}}\n\n"
        ));
        output.push_str(&format!(
            "pub async fn edit({parameter}: {model}) -> Page {{\n    inertia::render(\"{model}/Edit\", props! {{ item => {parameter} }})\n}}\n\n"
        ));
        output.push_str(&format!(
            "pub async fn update({parameter}: {model}, Valid(input): Valid<Update{model}Input>) -> laravel::Result<Redirect> {{\n    let service = {model}Service::default();\n    let {parameter} = service.update({parameter}, input).await?;\n\n    Ok(redirect!(show, &{parameter}))\n}}\n\n"
        ));
        output.push_str(&format!(
            "pub async fn destroy({parameter}: {model}) -> laravel::Result<Redirect> {{\n    let service = {model}Service::default();\n    service.delete({parameter}).await?;\n\n    Ok(redirect!(index))\n}}\n"
        ));
    } else {
        output.push_str(&format!(
            "pub async fn index() -> laravel::Result<Json<Vec<{model}>>> {{\n    let service = {model}Service::default();\n    let items = service.all().await?;\n\n    Ok(Json(items))\n}}\n\n"
        ));
        output.push_str(&format!(
            "pub async fn show({parameter}: {model}) -> laravel::Result<Json<{model}>> {{\n    Ok(Json({parameter}))\n}}\n\n"
        ));
        output.push_str(&format!(
            "pub async fn store(Valid(input): Valid<{model}Input>) -> laravel::Result<Json<{model}>> {{\n    let service = {model}Service::default();\n    let {parameter} = service.create(input).await?;\n\n    Ok(Json({parameter}))\n}}\n\n"
        ));
        output.push_str(&format!(
            "pub async fn update({parameter}: {model}, Valid(input): Valid<Update{model}Input>) -> laravel::Result<Json<{model}>> {{\n    let service = {model}Service::default();\n    let {parameter} = service.update({parameter}, input).await?;\n\n    Ok(Json({parameter}))\n}}\n\n"
        ));
        output.push_str(&format!(
            "pub async fn destroy({parameter}: {model}) -> laravel::Result<Redirect> {{\n    let service = {model}Service::default();\n    service.delete({parameter}).await?;\n\n    Ok(redirect!(index))\n}}\n"
        ));
    }

    output
}

fn render_migration(spec: &CrudSpec) -> String {
    let mut output = String::new();

    output.push_str("use laravel::db::AnyTransaction;\n\n");
    output.push_str("pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {\n");
    output.push_str(&format!(
        "    tx.schema()\n        .create({}, |table| {{\n            table.id();\n",
        rust_string(&spec.table)
    ));

    for field in &spec.fields {
        let mut call = field.kind.schema_call(&field.name);
        if field.optional {
            call.push_str(".nullable()");
        }
        output.push_str(&format!("            {call};\n"));
    }

    output.push_str("            table.timestamps();\n");
    output.push_str("        })\n        .await\n}\n");

    output
}

pub(super) fn render_route_lines(spec: &CrudSpec) -> Vec<String> {
    let module = &spec.handler_module;
    let route = &spec.route;
    let parameter = &spec.parameter;
    let mut lines = vec![
        format!("route.get(\"{route}\", crate::http::handlers::{module}::index);"),
        format!("route.post(\"{route}\", crate::http::handlers::{module}::store);"),
    ];

    if spec.use_view {
        lines.insert(
            1,
            format!("route.get(\"{route}/create\", crate::http::handlers::{module}::create);"),
        );
        lines.push(format!(
            "route.get(\"{route}/{{{parameter}}}\", crate::http::handlers::{module}::show);"
        ));
        lines.push(format!(
            "route.get(\"{route}/{{{parameter}}}/edit\", crate::http::handlers::{module}::edit);"
        ));
    } else {
        lines.push(format!(
            "route.get(\"{route}/{{{parameter}}}\", crate::http::handlers::{module}::show);"
        ));
    }

    lines.push(format!(
        "route.put(\"{route}/{{{parameter}}}\", crate::http::handlers::{module}::update);"
    ));
    lines.push(format!(
        "route.patch(\"{route}/{{{parameter}}}\", crate::http::handlers::{module}::update);"
    ));
    lines.push(format!(
        "route.delete(\"{route}/{{{parameter}}}\", crate::http::handlers::{module}::destroy);"
    ));

    lines
}

fn render_routes_file(lines: &[String]) -> String {
    let mut output = String::from("use laravel::prelude::*;\n\npub fn routes(route: &mut Router) {\n");
    for line in lines {
        output.push_str("    ");
        output.push_str(line);
        output.push('\n');
    }
    output.push_str("}\n");
    output
}

pub(super) fn insert_route_lines(content: &str, lines: &[String]) -> laravel::Result<Option<String>> {
    let missing: Vec<&String> = lines
        .iter()
        .filter(|line| !content.lines().any(|existing| existing.trim() == line.trim()))
        .collect();

    if missing.is_empty() {
        return Ok(None);
    }

    let function = content
        .find("pub fn routes")
        .ok_or_else(|| error("could not find `pub fn routes` in src/routes/web.rs"))?;
    let body = content[function..]
        .find('{')
        .map(|offset| function + offset + 1)
        .ok_or_else(|| error("could not find the routes function body in src/routes/web.rs"))?;
    let mut updated = String::with_capacity(content.len() + missing.len() * 120);
    updated.push_str(&content[..body]);
    updated.push('\n');

    for line in missing {
        updated.push_str("    ");
        updated.push_str(line);
        updated.push('\n');
    }

    updated.push_str(&content[body..]);

    Ok(Some(updated))
}

fn update_module_file(
    root: &Path,
    relative: &str,
    declarations: &[String],
    changes: &mut Vec<FileChange>,
) -> laravel::Result<()> {
    let path = root.join(relative);
    let existing = match fs::read_to_string(&path) {
        Ok(content) => Some(content),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };

    let content = match existing {
        Some(content) => append_missing_lines(&content, declarations),
        None => declarations.join("\n") + "\n",
    };

    let create_new = !path.exists();
    if create_new || fs::read_to_string(&path).ok().as_deref() != Some(content.as_str()) {
        changes.push(FileChange {
            path,
            content,
            create_new,
        });
    }

    Ok(())
}

fn append_missing_lines(content: &str, declarations: &[String]) -> String {
    let mut updated = content.to_owned();

    for declaration in declarations {
        if updated.lines().any(|line| line.trim() == declaration) {
            continue;
        }

        if !updated.is_empty() && !updated.ends_with('\n') {
            updated.push('\n');
        }

        updated.push_str(declaration);
        updated.push('\n');
    }

    updated
}

fn new_file(root: &Path, path: impl AsRef<Path>, content: String) -> FileChange {
    FileChange {
        path: root.join(path),
        content,
        create_new: true,
    }
}

fn preflight(changes: &[FileChange]) -> laravel::Result<()> {
    for change in changes {
        if !change.create_new {
            continue;
        }

        match fs::symlink_metadata(&change.path) {
            Ok(_) => {
                return Err(error(format!(
                    "refusing to overwrite existing file {}",
                    change.path.display()
                )));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }

    Ok(())
}

fn write_new(change: &FileChange) -> laravel::Result<()> {
    if let Some(parent) = change.path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut file = OpenOptions::new().write(true).create_new(true).open(&change.path)?;
    file.write_all(change.content.as_bytes())?;

    Ok(())
}

fn table_has_migration(root: &Path, table: &str) -> laravel::Result<bool> {
    let directory = root.join("database/migrations");
    if !directory.exists() {
        return Ok(false);
    }

    let expected_suffix = format!("_create_{table}_table.rs");
    let expected_create = format!(".create(\"{table}\"");

    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();

        if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
            continue;
        }

        let filename = entry.file_name();
        let filename = filename.to_string_lossy();

        if filename.ends_with(&expected_suffix) {
            return Ok(true);
        }

        let content = fs::read_to_string(path)?;
        let compact: String = content.chars().filter(|character| !character.is_whitespace()).collect();

        if compact.contains(&expected_create) {
            return Ok(true);
        }
    }

    Ok(false)
}

fn error(message: impl Into<String>) -> laravel::Error {
    laravel::Error::msg(message.into())
}
