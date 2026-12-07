use std::collections::HashSet;
use std::fs;

use laravel::console::{Console, command};
use laravel::str::Str;

use super::make_crud::{CrudSpec, Field, FieldType, generate_view, normalize_identifier};

/// Add Inertia + React pages to an existing generated CRUD resource.
#[command("make:view")]
pub async fn make_view(
    /// The existing resource or table name, such as products.
    entity: String,
    /// Optional field overrides in NAME:TYPE form. Fields are inferred from the existing model when omitted.
    #[arg(long = "field", value_name = "NAME:TYPE")]
    fields: Vec<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let root = std::env::current_dir()?;
    let spec = build_spec(&root, &entity, &fields).map_err(|error| laravel::Error::msg(error))?;
    let files = generate_view(&root, &spec)?;

    for path in files {
        console.line(format!("Created {}", path.display()));
    }

    console.success(format!("{} views added at {}.", spec.model, spec.route));
    console.note("Next steps", "Run `npm run build` or start the Vite dev server.");

    Ok(())
}

fn build_spec(root: &std::path::Path, entity: &str, field_specs: &[String]) -> Result<CrudSpec, String> {
    let entity_module = normalize_identifier(entity, "entity name")?;
    let table = entity_module.plural();
    let singular = table.singular();
    let model = singular.studly();

    if !field_specs.is_empty() {
        return CrudSpec::parse(&model, &table, field_specs, true);
    }

    let model_path = root.join(format!("src/models/{singular}.rs"));
    let input_path = root.join(format!("src/inputs/{singular}.rs"));
    let model_source =
        fs::read_to_string(&model_path).map_err(|error| format!("cannot read {}: {error}", model_path.display()))?;
    let input_source =
        fs::read_to_string(&input_path).map_err(|error| format!("cannot read {}: {error}", input_path.display()))?;
    let fields = infer_fields(&model_source, &input_source)?;

    Ok(CrudSpec {
        label: model.clone(),
        plural_label: table.studly(),
        model,
        model_module: singular.clone(),
        handler_module: table.clone(),
        route: format!("/{table}"),
        parameter: singular,
        table,
        use_view: true,
        fields,
    })
}

fn infer_fields(model_source: &str, input_source: &str) -> Result<Vec<Field>, String> {
    let email_fields = fields_with_rule(input_source, "email");
    let long_string_fields = fields_with_rule(input_source, "max_length");
    let mut fields = Vec::new();

    for line in model_source.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("pub ") else {
            continue;
        };
        let Some((name, ty)) = rest.split_once(':') else {
            continue;
        };
        let name = name.trim().trim_start_matches("r#");
        if matches!(name, "id" | "created_at" | "updated_at") {
            continue;
        }

        let name = normalize_identifier(name, "field name")?;
        let ty = ty.trim().trim_end_matches(',');
        let optional = ty.starts_with("Option<") && ty.ends_with('>');
        let base_type = if optional { &ty[7..ty.len() - 1] } else { ty };
        let kind = match base_type {
            "String" if email_fields.contains(&name) => FieldType::Email,
            "String" if long_string_fields.contains(&name) => FieldType::String,
            "String" => FieldType::Text,
            "PasswordHash" => FieldType::Password,
            "i32" => FieldType::Integer,
            "i64" => FieldType::BigInteger,
            "bool" => FieldType::Boolean,
            "Decimal" => FieldType::Decimal,
            "f64" => FieldType::Float,
            "Date" => FieldType::Date,
            "Timestamp" => FieldType::Timestamp,
            "Uuid" => FieldType::Uuid,
            "Ulid" => FieldType::Ulid,
            _ => return Err(format!("cannot infer a view field type for `{name}: {ty}`")),
        };

        fields.push(Field { name, kind, optional });
    }

    if fields.is_empty() {
        return Err("no model fields were found; pass explicit --field definitions instead".to_owned());
    }

    Ok(fields)
}

fn fields_with_rule(input_source: &str, rule: &str) -> HashSet<String> {
    let mut fields = HashSet::new();
    let mut attributes = Vec::new();

    for line in input_source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("#[validate(") {
            attributes.push(trimmed);
            continue;
        }

        let Some(rest) = trimmed.strip_prefix("pub ") else {
            continue;
        };
        let Some((name, _)) = rest.split_once(':') else {
            continue;
        };
        let name = name.trim().trim_start_matches("r#");

        if attributes.iter().any(|attribute| attribute.contains(rule)) {
            fields.insert(name.to_owned());
        }

        attributes.clear();
    }

    fields
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::super::make_crud::generate_at;
    use super::*;

    static NEXT_PROJECT: AtomicU64 = AtomicU64::new(0);

    struct TempProject {
        root: PathBuf,
    }

    impl TempProject {
        fn new() -> Self {
            let id = NEXT_PROJECT.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!("larust-make-view-{}-{id}", std::process::id()));
            fs::create_dir_all(&root).unwrap();
            fs::write(root.join("Cargo.toml"), "[package]\nname = \"fixture\"\n").unwrap();
            Self { root }
        }

        fn read(&self, relative: &str) -> String {
            fs::read_to_string(self.root.join(relative)).unwrap()
        }
    }

    impl Drop for TempProject {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn backend(spec: &CrudSpec, project: &TempProject) {
        generate_at(&project.root, spec, "2026_12_07_120000_000000").unwrap();
    }

    #[test]
    fn infers_fields_from_the_existing_model_and_input() {
        let project = TempProject::new();
        let spec = CrudSpec::parse(
            "Product",
            "products",
            &[
                "name:string".to_owned(),
                "description:text?".to_owned(),
                "price:decimal".to_owned(),
                "active:boolean".to_owned(),
                "launch_at:timestamp?".to_owned(),
            ],
            false,
        )
        .unwrap();
        backend(&spec, &project);

        let inferred = build_spec(&project.root, "products", &[]).unwrap();

        assert_eq!(inferred.model, "Product");
        assert_eq!(inferred.table, "products");
        assert_eq!(inferred.fields.len(), 5);
        assert_eq!(inferred.fields[0].kind, FieldType::String);
        assert_eq!(inferred.fields[1].kind, FieldType::Text);
        assert!(inferred.fields[1].optional);
        assert_eq!(inferred.fields[2].kind, FieldType::Decimal);
        assert_eq!(inferred.fields[3].kind, FieldType::Boolean);
        assert_eq!(inferred.fields[4].kind, FieldType::Timestamp);
        assert!(inferred.fields[4].optional);
    }

    #[test]
    fn adds_pages_and_upgrades_the_generated_handler_and_routes() {
        let project = TempProject::new();
        let spec = CrudSpec::parse(
            "Product",
            "products",
            &["name:string".to_owned(), "price:decimal".to_owned()],
            false,
        )
        .unwrap();
        backend(&spec, &project);
        let model_before = project.read("src/models/product.rs");

        let view_spec = build_spec(&project.root, "products", &[]).unwrap();
        generate_view(&project.root, &view_spec).unwrap();

        assert!(project.root.join("resources/js/pages/Product/Index.tsx").exists());
        assert!(project.root.join("resources/js/pages/Product/Create.tsx").exists());
        assert!(project.root.join("resources/js/pages/Product/Edit.tsx").exists());
        assert!(project.root.join("resources/js/pages/Product/Show.tsx").exists());
        assert!(
            project
                .read("src/http/handlers/products.rs")
                .contains("inertia::render")
        );
        let routes = project.read("src/routes/web.rs");
        assert!(routes.contains("/products/create"));
        assert!(routes.contains("/products/{product}/edit"));
        assert_eq!(project.read("src/models/product.rs"), model_before);
    }

    #[test]
    fn refuses_to_overwrite_a_customized_handler() {
        let project = TempProject::new();
        let spec = CrudSpec::parse("Product", "products", &["name:string".to_owned()], false).unwrap();
        backend(&spec, &project);
        let handler_path = project.root.join("src/http/handlers/products.rs");
        let mut handler = fs::read_to_string(&handler_path).unwrap();
        handler.push_str("\n// custom business logic\n");
        fs::write(&handler_path, handler).unwrap();

        let view_spec = build_spec(&project.root, "products", &[]).unwrap();
        let error = generate_view(&project.root, &view_spec).unwrap_err();

        assert!(error.to_string().contains("custom changes"));
        assert!(!project.root.join("resources/js/pages/Product/Index.tsx").exists());
    }

    #[test]
    fn refuses_to_overwrite_existing_pages() {
        let project = TempProject::new();
        let spec = CrudSpec::parse("Product", "products", &["name:string".to_owned()], false).unwrap();
        backend(&spec, &project);
        let view_spec = build_spec(&project.root, "products", &[]).unwrap();
        generate_view(&project.root, &view_spec).unwrap();

        let error = generate_view(&project.root, &view_spec).unwrap_err();

        assert!(error.to_string().contains("refusing to overwrite"));
    }
}
