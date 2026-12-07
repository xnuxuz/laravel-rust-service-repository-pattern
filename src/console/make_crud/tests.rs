use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use super::render;
use super::spec::{CrudSpec, FieldType};

static NEXT_PROJECT: AtomicU64 = AtomicU64::new(0);

struct TempProject {
    root: PathBuf,
}

impl TempProject {
    fn new() -> Self {
        let id = NEXT_PROJECT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("larust-make-crud-{}-{id}", std::process::id()));
        fs::create_dir_all(root.join("src/routes")).unwrap();
        fs::create_dir_all(root.join("src/models")).unwrap();
        fs::create_dir_all(root.join("src/http/handlers")).unwrap();
        fs::create_dir_all(root.join("database/migrations")).unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"fixture\"\n").unwrap();
        fs::write(
            root.join("src/lib.rs"),
            "pub mod http;\npub mod models;\npub mod routes;\n",
        )
        .unwrap();
        fs::write(root.join("src/models/mod.rs"), "mod user;\n").unwrap();
        fs::write(root.join("src/http/handlers/mod.rs"), "pub mod welcome;\n").unwrap();
        fs::write(
            root.join("src/routes/web.rs"),
            "use laravel::prelude::*;\n\npub fn routes(route: &mut Router) {\n    route.get(\"/\", crate::http::handlers::welcome::show);\n}\n",
        )
        .unwrap();

        Self { root }
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.root.join(relative)).unwrap()
    }

    fn exists(&self, relative: &str) -> bool {
        self.root.join(relative).exists()
    }
}

impl Drop for TempProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn generate(root: &std::path::Path, spec: &CrudSpec) -> laravel::Result<Vec<PathBuf>> {
    render::generate_at(root, spec, "2026_12_07_120000_000000")
}

fn product_spec(use_view: bool) -> CrudSpec {
    CrudSpec::parse(
        "Product",
        "products",
        &[
            "name:string".to_owned(),
            "price:decimal".to_owned(),
            "stock:integer".to_owned(),
            "active:boolean".to_owned(),
        ],
        use_view,
    )
    .unwrap()
}

#[test]
fn names_and_fields_are_normalized() {
    let spec = CrudSpec::parse(
        "blog_post",
        "BlogPost",
        &["title:string".to_owned(), "publishedAt:timestamp?".to_owned()],
        true,
    )
    .unwrap();

    assert_eq!(spec.model, "BlogPost");
    assert_eq!(spec.model_module, "blog_post");
    assert_eq!(spec.table, "blog_posts");
    assert_eq!(spec.handler_module, "blog_posts");
    assert_eq!(spec.route, "/blog_posts");
    assert_eq!(spec.parameter, "blog_post");
    assert_eq!(spec.fields[0].name, "title");
    assert_eq!(spec.fields[1].name, "published_at");
    assert!(spec.fields[1].optional);
}

#[test]
fn defaults_and_invalid_field_definitions_are_rejected() {
    let defaults = CrudSpec::parse("Product", "products", &[], false).unwrap();
    assert_eq!(defaults.fields.len(), 1);
    assert_eq!(defaults.fields[0].name, "name");
    assert_eq!(defaults.fields[0].kind, FieldType::String);

    let error = CrudSpec::parse(
        "Product",
        "products",
        &["displayName:string".to_owned(), "display_name:text".to_owned()],
        false,
    )
    .unwrap_err();
    assert!(error.contains("duplicate field"));

    let error = CrudSpec::parse("Post", "posts", &["id:string".to_owned()], false).unwrap_err();
    assert!(error.contains("generated automatically"));

    let error = CrudSpec::parse("Product", "products", &["price:money".to_owned()], false).unwrap_err();
    assert!(error.contains("unsupported field type"));

    let error = CrudSpec::parse("Product", "products", &["name".to_owned()], false).unwrap_err();
    assert!(error.contains("NAME:TYPE"));
}

#[test]
fn field_types_drive_models_inputs_and_migrations() {
    let project = TempProject::new();
    let spec = CrudSpec::parse(
        "InventoryItem",
        "inventory_items",
        &[
            "name:varchar".to_owned(),
            "description:text?".to_owned(),
            "quantity:int".to_owned(),
            "serial:bigint".to_owned(),
            "available:bool".to_owned(),
            "cost:decimal".to_owned(),
            "weight:double".to_owned(),
            "launch_on:date".to_owned(),
            "launch_at:datetime".to_owned(),
            "external_id:uuid".to_owned(),
            "token:ulid".to_owned(),
            "contact:email".to_owned(),
            "secret:password".to_owned(),
            "recovery:password?".to_owned(),
        ],
        false,
    )
    .unwrap();

    generate(&project.root, &spec).unwrap();

    let model = project.read("src/models/inventory_item.rs");
    assert!(model.contains("pub name: String"));
    assert!(model.contains("pub description: Option<String>"));
    assert!(model.contains("pub quantity: i32"));
    assert!(model.contains("pub serial: i64"));
    assert!(model.contains("pub available: bool"));
    assert!(model.contains("pub cost: Decimal"));
    assert!(model.contains("pub weight: f64"));
    assert!(model.contains("pub launch_on: Date"));
    assert!(model.contains("pub launch_at: Timestamp"));
    assert!(model.contains("pub external_id: Uuid"));
    assert!(model.contains("pub token: Ulid"));
    assert!(model.contains("#[serde(skip)]\n    pub secret: PasswordHash"));
    assert!(model.contains("#[serde(skip)]\n    pub recovery: Option<PasswordHash>"));

    let input = project.read("src/inputs/inventory_item.rs");
    assert!(input.contains("#[validate(required, max_length(255))]"));
    assert!(input.contains("#[validate(required, email, max_length(255))]"));
    assert!(input.contains("#[validate(required, password)]"));
    assert!(input.contains("#[validate(required, date)]"));
    assert!(input.contains("#[validate(required, datetime)]"));
    assert!(input.contains("pub launch_at: Sometimes<Timestamp>"));
    assert!(input.contains("pub description: Sometimes<Option<String>>"));
    assert!(input.contains("#[fill(skip)]\n    #[validate(password)]\n    pub recovery: Option<Password>"));

    let repository = project.read("src/repositories/inventory_item.rs");
    assert!(repository.contains("InventoryItemRepository"));
    assert!(repository.contains("Sometimes::Present(password)"));
    assert!(repository.contains("None::<PasswordHash>"));

    let migration_path = fs::read_dir(project.root.join("database/migrations"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("_create_inventory_items_table.rs")
        })
        .unwrap();
    let migration = fs::read_to_string(migration_path).unwrap();
    assert!(migration.contains("table.integer(\"quantity\")"));
    assert!(migration.contains("table.big_integer(\"serial\")"));
    assert!(migration.contains("table.boolean(\"available\")"));
    assert!(migration.contains("table.decimal(\"cost\", 10, 2)"));
    assert!(migration.contains("table.float(\"weight\")"));
    assert!(migration.contains("table.date(\"launch_on\")"));
    assert!(migration.contains("table.timestamp(\"launch_at\")"));
    assert!(migration.contains("table.uuid(\"external_id\")"));
    assert!(migration.contains("table.ulid(\"token\")"));
    assert!(migration.contains("table.text(\"description\").nullable()"));
}

#[test]
fn generates_layered_backend_without_views() {
    let project = TempProject::new();
    let spec = product_spec(false);

    let files = generate(&project.root, &spec).unwrap();

    assert!(files.iter().any(|path| path.ends_with("src/models/product.rs")));
    assert!(project.exists("src/inputs/product.rs"));
    assert!(project.exists("src/repositories/product.rs"));
    assert!(project.exists("src/services/product.rs"));
    assert!(project.exists("src/http/handlers/products.rs"));
    assert!(!project.exists("resources/js/pages/Product"));

    let handler = project.read("src/http/handlers/products.rs");
    assert!(handler.contains("Json<Vec<Product>>"));
    assert!(handler.contains("ProductService::default()"));
    assert!(!handler.contains("inertia::render"));
    assert!(!handler.contains("pub async fn create"));
    assert!(!handler.contains("pub async fn edit"));

    let service = project.read("src/services/product.rs");
    assert!(service.contains("pub struct ProductService"));
    assert!(service.contains("repository: ProductRepository"));
    assert!(service.contains("self.repository.create(input).await"));

    let routes = project.read("src/routes/web.rs");
    assert!(routes.contains("route.get(\"/products\", crate::http::handlers::products::index);"));
    assert!(routes.contains("route.post(\"/products\", crate::http::handlers::products::store);"));
    assert!(routes.contains("route.get(\"/products/{product}\", crate::http::handlers::products::show);"));
    assert!(routes.contains("route.put(\"/products/{product}\", crate::http::handlers::products::update);"));
    assert!(routes.contains("route.patch(\"/products/{product}\", crate::http::handlers::products::update);"));
    assert!(routes.contains("route.delete(\"/products/{product}\", crate::http::handlers::products::destroy);"));
    assert!(!routes.contains("/products/create"));
    assert!(!routes.contains("/products/{product}/edit"));

    let lib = project.read("src/lib.rs");
    assert_eq!(lib.matches("pub mod inputs;").count(), 1);
    assert_eq!(lib.matches("pub mod repositories;").count(), 1);
    assert_eq!(lib.matches("pub mod services;").count(), 1);
}

#[test]
fn generates_inertia_pages_and_form_routes() {
    let project = TempProject::new();
    let spec = CrudSpec::parse(
        "Account",
        "accounts",
        &[
            "name:string".to_owned(),
            "email:email".to_owned(),
            "password:password".to_owned(),
            "active:boolean".to_owned(),
            "launch_at:timestamp?".to_owned(),
        ],
        true,
    )
    .unwrap();

    generate(&project.root, &spec).unwrap();

    assert!(project.exists("resources/js/pages/Account/types.ts"));
    assert!(project.exists("resources/js/pages/Account/Index.tsx"));
    assert!(project.exists("resources/js/pages/Account/Create.tsx"));
    assert!(project.exists("resources/js/pages/Account/Edit.tsx"));
    assert!(project.exists("resources/js/pages/Account/Show.tsx"));

    let types = project.read("resources/js/pages/Account/types.ts");
    assert!(types.contains("name: string;"));
    assert!(types.contains("active: boolean;"));
    assert!(types.contains("launch_at: string | null;"));
    assert!(!types.contains("password"));

    let index = project.read("resources/js/pages/Account/Index.tsx");
    assert!(index.contains("items: Account[]"));
    assert!(!index.contains("password"));
    assert!(index.contains("href={`/accounts/${item.id}`}"));

    let create = project.read("resources/js/pages/Account/Create.tsx");
    assert!(create.contains("method=\"post\""));
    assert!(create.contains("name=\"password\""));
    assert!(create.contains("type=\"password\""));
    assert!(create.contains("required"));

    let edit = project.read("resources/js/pages/Account/Edit.tsx");
    assert!(edit.contains("method=\"patch\""));
    assert!(edit.contains("action={`/accounts/${item.id}`}"));
    assert!(edit.contains("Leave blank to keep the current password."));
    assert!(
        !edit
            .lines()
            .find(|line| line.contains("name=\"password\""))
            .unwrap()
            .contains("defaultValue")
    );

    let show = project.read("resources/js/pages/Account/Show.tsx");
    assert!(!show.contains("password"));
    assert!(show.contains("form.delete(`/accounts/${item.id}`)"));
    assert!(show.contains("href={`/accounts/${item.id}/edit`}"));

    let handler = project.read("src/http/handlers/accounts.rs");
    assert!(handler.contains("inertia::render(\"Account/Index\""));
    assert!(handler.contains("pub async fn create"));
    assert!(handler.contains("pub async fn edit"));

    let routes = project.read("src/routes/web.rs");
    assert!(routes.contains("/accounts/create"));
    assert!(routes.contains("/accounts/{account}/edit"));
}

#[test]
fn refuses_to_overwrite_before_writing_anything() {
    let project = TempProject::new();
    fs::write(project.root.join("src/models/product.rs"), "existing").unwrap();

    let error = generate(&project.root, &product_spec(false)).unwrap_err();

    assert!(error.to_string().contains("refusing to overwrite"));
    assert!(!project.exists("src/inputs/product.rs"));
    assert!(!project.exists("src/repositories/product.rs"));
    assert!(!project.exists("src/services/product.rs"));
}

#[test]
fn refuses_a_table_that_already_has_a_migration() {
    let project = TempProject::new();
    fs::write(
        project.root.join("database/migrations/2026_12_07_000000_create_products_table.rs"),
        "pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {\n    tx.schema().create(\"products\", |table| { table.id(); }).await\n}\n",
    )
    .unwrap();

    let error = generate(&project.root, &product_spec(false)).unwrap_err();

    assert!(error.to_string().contains("already has a migration"));
    assert!(!project.exists("src/models/product.rs"));
}

#[test]
fn module_and_route_updates_do_not_duplicate_declarations() {
    let project = TempProject::new();
    fs::write(project.root.join("src/models/mod.rs"), "mod user;\nmod product;\n").unwrap();
    fs::write(
        project.root.join("src/routes/web.rs"),
        "use laravel::prelude::*;\n\npub fn routes(route: &mut Router) {\n    route.get(\"/products\", crate::http::handlers::products::index);\n}\n",
    )
    .unwrap();

    generate(&project.root, &product_spec(false)).unwrap();
    generate(
        &project.root,
        &CrudSpec::parse("Category", "categories", &["title:string".to_owned()], false).unwrap(),
    )
    .unwrap();

    let models = project.read("src/models/mod.rs");
    assert_eq!(models.matches("mod product;").count(), 1);
    assert_eq!(models.matches("mod category;").count(), 1);

    let routes = project.read("src/routes/web.rs");
    assert_eq!(
        routes
            .matches("route.get(\"/products\", crate::http::handlers::products::index);")
            .count(),
        1
    );
    assert!(routes.contains("route.get(\"/categories\", crate::http::handlers::categories::index);"));
}

#[test]
fn raw_identifiers_are_supported() {
    let project = TempProject::new();
    let spec = CrudSpec::parse("Type", "types", &["type:string".to_owned()], false).unwrap();

    generate(&project.root, &spec).unwrap();

    let model = project.read("src/models/type.rs");
    assert!(model.contains("pub r#type: String"));
    let input = project.read("src/inputs/type.rs");
    assert!(input.contains("pub r#type: String"));
    let handler = project.read("src/http/handlers/types.rs");
    assert!(handler.contains("r#type: Type"));
    let routes = project.read("src/routes/web.rs");
    assert!(routes.contains("/types/{type}"));
}

#[test]
fn route_insertion_is_idempotent() {
    let routes = "use laravel::prelude::*;\n\npub fn routes(route: &mut Router) {\n    route.get(\"/\", welcome);\n}\n";
    let spec = product_spec(false);
    let lines = render::render_route_lines(&spec);

    let once = render::insert_route_lines(routes, &lines).unwrap().unwrap();
    let twice = render::insert_route_lines(&once, &lines).unwrap();

    assert!(twice.is_none());
}

#[test]
fn project_root_is_required() {
    let project = TempProject::new();
    fs::remove_file(project.root.join("Cargo.toml")).unwrap();

    let error = generate(&project.root, &product_spec(false)).unwrap_err();

    assert!(error.to_string().contains("project root"));
}
