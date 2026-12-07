mod frontend;
mod render;
mod spec;

#[cfg(test)]
mod tests;

use laravel::console::{Console, command};

use self::render::generate;
#[cfg(test)]
pub(super) use self::render::generate_at;
pub(super) use self::render::generate_view;
pub(super) use self::spec::{CrudSpec, Field, FieldType, normalize_identifier};

/// Scaffold a CRUD resource with validation, repository, service, handlers, routes, and optional Inertia pages.
#[command("make:crud")]
pub async fn make_crud(
    /// The model name, such as Product or BlogPost.
    model: String,
    /// The entity or table name, such as products or blog_posts.
    entity: String,
    /// Generate Inertia + React pages and form routes.
    #[arg(long = "useView", alias = "use-view")]
    use_view: bool,
    /// A field definition in NAME:TYPE form. Add `?` for nullable fields. Repeat for multiple fields.
    #[arg(long = "field", value_name = "NAME:TYPE")]
    fields: Vec<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let spec = CrudSpec::parse(&model, &entity, &fields, use_view).map_err(|error| laravel::Error::msg(error))?;
    let root = std::env::current_dir()?;
    let files = generate(&root, &spec)?;

    for path in files {
        console.line(format!("Created {}", path.display()));
    }

    console.success(format!("{} CRUD scaffolded at {}.", spec.model, spec.route));

    if spec.use_view {
        console.note(
            "Next steps",
            "Run `laravel migrate`, then `npm run build` or start the Vite dev server.",
        );
    } else {
        console.note(
            "Next steps",
            "Run `laravel migrate`. JSON routes are registered without Inertia pages.",
        );
    }

    Ok(())
}
